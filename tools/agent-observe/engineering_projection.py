"""Bounded, non-executing projection of a subset of native parameter expressions.

No Python evaluation: only literals, named parameters, + - * / and explicit
mm/in/N/kN units are admitted. Unsupported native syntax is refused.
"""
import ast
import math
import re
import engineering_program as ep

class ProjectionError(ValueError):pass

_QUANTITY=re.compile(r'(?<![\w.])((?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)\s*(mm|in|kN|N)\b')
_OP={ast.Add:'add',ast.Sub:'subtract',ast.Mult:'multiply',ast.Div:'divide'}

def expression_tree(source):
 if not isinstance(source,str) or len(source)>1024:raise ProjectionError('invalid native expression')
 try:tree=ast.parse(_QUANTITY.sub(lambda m:f"quantity({m.group(1)},'{m.group(2)}')",source),mode='eval')
 except (SyntaxError,ValueError) as e:raise ProjectionError('unsupported native expression') from e
 def convert(node,depth=0):
  if depth>32:raise ProjectionError('expression nesting limit exceeded')
  if isinstance(node,ast.Constant) and type(node.value) in (int,float) and math.isfinite(node.value):return {'value':node.value,'unit':'1'}
  if isinstance(node,ast.Name):return {'ref':node.id}
  if isinstance(node,ast.UnaryOp) and isinstance(node.op,(ast.USub,ast.UAdd)):
   value=convert(node.operand,depth+1)
   return value if isinstance(node.op,ast.UAdd) else {'op':'multiply','args':[{'value':-1,'unit':'1'},value]}
  if isinstance(node,ast.BinOp) and type(node.op) in _OP:return {'op':_OP[type(node.op)],'args':[convert(node.left,depth+1),convert(node.right,depth+1)]}
  if isinstance(node,ast.Call) and isinstance(node.func,ast.Name) and node.func.id=='quantity' and len(node.args)==2 and not node.keywords:
   a,b=node.args
   if isinstance(a,ast.Constant) and type(a.value) in (int,float) and isinstance(b,ast.Constant) and b.value in ep._UNITS:
    return {'value':a.value,'unit':b.value}
  raise ProjectionError('unsupported native expression syntax')
 return convert(tree.body)

def project(name,rows,projected,changed,active=None):
 if name in changed:
  if name not in projected:raise ProjectionError('changed parameter missing')
  return projected[name]
 if name not in rows:raise ProjectionError('unknown parameter '+str(name))
 active=set() if active is None else set(active)
 if name in active:raise ProjectionError('cyclic parameter dependency')
 active.add(name);row=rows[name];uses=row.get('uses')
 if not isinstance(uses,list) or any(not isinstance(x,str) for x in uses):raise ProjectionError('dependency metadata unavailable')
 def affected(dep,seen):
  if dep in changed:return True
  if dep not in rows:raise ProjectionError('unknown dependency '+dep)
  if dep in seen:raise ProjectionError('cyclic parameter dependency')
  nested=rows[dep].get('uses')
  if not isinstance(nested,list) or any(not isinstance(x,str) for x in nested):raise ProjectionError('dependency metadata unavailable')
  return any(affected(child,seen|{dep}) for child in nested)
 if not any(affected(dep,active) for dep in uses):
  if name not in projected:raise ProjectionError('parameter value unavailable')
  return projected[name]
 tree=expression_tree(row.get('expression'))
 deps={dep:project(dep,rows,projected,changed,active) for dep in uses}
 try:dimension,value=ep._expr(tree,deps)
 except (ValueError,KeyError,TypeError) as e:raise ProjectionError('cannot project '+name+': '+str(e)) from e
 unit='1' if row.get('unit')=='' else row.get('unit')
 if unit not in ep._UNITS or ep._UNITS[unit][0]!=dimension:raise ProjectionError('projected units do not match native parameter '+name)
 base={'length':'mm','force':'N','scalar':'1'}
 return {'value':value,'unit':base[dimension]}
