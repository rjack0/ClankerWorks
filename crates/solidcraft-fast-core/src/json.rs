//! Small standard-library JSON value/parser for the fast core.
//! Object keys sort like serde_json's default map; duplicate keys keep the last value.
#![forbid(unsafe_code)]
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone,Debug,PartialEq)]
pub enum Value { Null,Bool(bool),I64(i64),U64(u64),F64(f64),String(String),Array(Vec<Value>),Object(BTreeMap<String,Value>) }
impl Value {
    pub fn get(&self,key:&str)->Option<&Value>{if let Self::Object(o)=self{o.get(key)}else{None}}
    pub fn as_array(&self)->Option<&Vec<Value>>{if let Self::Array(a)=self{Some(a)}else{None}}
    pub fn as_str(&self)->Option<&str>{if let Self::String(s)=self{Some(s)}else{None}}
    pub fn as_f64(&self)->Option<f64>{match self{Self::I64(n)=>Some(*n as f64),Self::U64(n)=>Some(*n as f64),Self::F64(n)=>Some(*n),_=>None}}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Error {pub offset:usize,pub message:&'static str}
impl fmt::Display for Error{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{write!(f,"{} at byte {}",self.message,self.offset)}}
impl std::error::Error for Error{}

/// Parse one complete UTF-8 JSON value, with serde_json's default 128-container depth limit.
pub fn from_slice(bytes:&[u8])->Result<Value,Error>{
    let text=std::str::from_utf8(bytes).map_err(|e|Error{offset:e.valid_up_to(),message:"invalid UTF-8"})?;
    let mut p=Parser{input:text.as_bytes(),pos:0};let value=p.value(0)?;p.ws();if p.pos!=p.input.len(){return p.fail("trailing characters")};Ok(value)
}
struct Parser<'a>{input:&'a[u8],pos:usize}
impl Parser<'_>{
    fn fail<T>(&self,message:&'static str)->Result<T,Error>{Err(Error{offset:self.pos,message})}
    fn ws(&mut self){while matches!(self.input.get(self.pos),Some(b' '|b'\n'|b'\r'|b'\t')){self.pos+=1}}
    fn eat(&mut self,c:u8)->bool{if self.input.get(self.pos)==Some(&c){self.pos+=1;true}else{false}}
    fn value(&mut self,depth:usize)->Result<Value,Error>{
        self.ws();match self.input.get(self.pos).copied(){
            Some(b'n')=>{self.literal(b"null")?;Ok(Value::Null)},Some(b't')=>{self.literal(b"true")?;Ok(Value::Bool(true))},Some(b'f')=>{self.literal(b"false")?;Ok(Value::Bool(false))},
            Some(b'"')=>Ok(Value::String(self.string()?)),Some(b'[')=>self.array(depth),Some(b'{')=>self.object(depth),Some(b'-'|b'0'..=b'9')=>self.number(),
            Some(_)=>self.fail("expected JSON value"),None=>self.fail("unexpected end of input")}
    }
    fn literal(&mut self,l:&[u8])->Result<(),Error>{if self.input.get(self.pos..self.pos+l.len())==Some(l){self.pos+=l.len();Ok(())}else{self.fail("invalid literal")}}
    fn array(&mut self,depth:usize)->Result<Value,Error>{
        if depth>=127{return self.fail("recursion limit exceeded")};self.pos+=1;self.ws();let mut a=Vec::new();if self.eat(b']'){return Ok(Value::Array(a))}
        loop{a.push(self.value(depth+1)?);self.ws();if self.eat(b']'){return Ok(Value::Array(a))}if !self.eat(b','){return self.fail("expected comma or closing bracket")}}
    }
    fn object(&mut self,depth:usize)->Result<Value,Error>{
        if depth>=127{return self.fail("recursion limit exceeded")};self.pos+=1;self.ws();let mut o=BTreeMap::new();if self.eat(b'}'){return Ok(Value::Object(o))}
        loop{self.ws();if self.input.get(self.pos)!=Some(&b'"'){return self.fail("expected object key")};let key=self.string()?;self.ws();if !self.eat(b':'){return self.fail("expected colon")};let val=self.value(depth+1)?;o.insert(key,val);self.ws();if self.eat(b'}'){return Ok(Value::Object(o))}if !self.eat(b','){return self.fail("expected comma or closing brace")}}
    }
    fn hex4(&mut self)->Result<u16,Error>{let mut v=0u16;for _ in 0..4 {let Some(c)=self.input.get(self.pos).copied()else{return self.fail("incomplete Unicode escape")};self.pos+=1;let n=match c{b'0'..=b'9'=>c-b'0',b'a'..=b'f'=>c-b'a'+10,b'A'..=b'F'=>c-b'A'+10,_=>return self.fail("invalid Unicode escape")};v=v*16+n as u16;}Ok(v)}
    fn string(&mut self)->Result<String,Error>{
        self.pos+=1;let mut out=String::new();let mut start=self.pos;
        loop{let Some(c)=self.input.get(self.pos).copied()else{return self.fail("unterminated string")};match c{
            b'"'=>{out.push_str(std::str::from_utf8(&self.input[start..self.pos]).map_err(|_|Error{offset:self.pos,message:"invalid UTF-8"})?);self.pos+=1;return Ok(out)},
            b'\\'=>{out.push_str(std::str::from_utf8(&self.input[start..self.pos]).map_err(|_|Error{offset:self.pos,message:"invalid UTF-8"})?);self.pos+=1;let Some(e)=self.input.get(self.pos).copied()else{return self.fail("incomplete escape")};self.pos+=1;match e{
                b'"'=>out.push('"'),b'\\'=>out.push('\\'),b'/'=>out.push('/'),b'b'=>out.push('\u{8}'),b'f'=>out.push('\u{c}'),b'n'=>out.push('\n'),b'r'=>out.push('\r'),b't'=>out.push('\t'),b'u'=>{let hi=self.hex4()?;let cp=if (0xD800..=0xDBFF).contains(&hi){if !self.eat(b'\\')||!self.eat(b'u'){return self.fail("missing low surrogate")};let lo=self.hex4()?;if !(0xDC00..=0xDFFF).contains(&lo){return self.fail("invalid low surrogate")};0x10000+(((hi as u32-0xD800)<<10)|(lo as u32-0xDC00))}else if (0xDC00..=0xDFFF).contains(&hi){return self.fail("unexpected low surrogate")}else{hi as u32};let Some(ch)=char::from_u32(cp)else{return self.fail("invalid Unicode scalar")};out.push(ch)},_=>return self.fail("invalid escape")};start=self.pos},
            0..=31=>return self.fail("control character in string"),_=>self.pos+=1}}
    }
    fn number(&mut self)->Result<Value,Error>{
        let start=self.pos;self.eat(b'-');match self.input.get(self.pos){Some(b'0')=>{self.pos+=1;if matches!(self.input.get(self.pos),Some(b'0'..=b'9')){return self.fail("leading zero")}},Some(b'1'..=b'9')=>{self.pos+=1;while matches!(self.input.get(self.pos),Some(b'0'..=b'9')){self.pos+=1}},_=>return self.fail("invalid number")};
        let mut float=false;if self.eat(b'.'){float=true;let n=self.pos;while matches!(self.input.get(self.pos),Some(b'0'..=b'9')){self.pos+=1}if n==self.pos{return self.fail("missing fraction digits")}}
        if matches!(self.input.get(self.pos),Some(b'e'|b'E')){float=true;self.pos+=1;if matches!(self.input.get(self.pos),Some(b'+'|b'-')){self.pos+=1}let n=self.pos;while matches!(self.input.get(self.pos),Some(b'0'..=b'9')){self.pos+=1}if n==self.pos{return self.fail("missing exponent digits")}}
        let text=std::str::from_utf8(&self.input[start..self.pos]).map_err(|_|Error{offset:start,message:"invalid number"})?;
        if !float && text!="-0" {if text.starts_with('-'){if let Ok(v)=text.parse::<i64>(){return Ok(Value::I64(v))}}else if let Ok(v)=text.parse::<u64>(){return Ok(Value::U64(v))}}
        match text.parse::<f64>(){Ok(v) if v.is_finite()=>Ok(Value::F64(v)),_=>self.fail("number out of range")}
    }
}
/// Serialize JSON; nonfinite floats are rejected rather than emitting invalid JSON.
pub fn to_string(v:&Value)->Result<String,Error>{let mut s=String::new();write_value(v,&mut s,0)?;Ok(s)}
fn write_value(v:&Value,out:&mut String,depth:usize)->Result<(),Error>{
    if depth>127{return Err(Error{offset:0,message:"recursion limit exceeded"})}match v {
        Value::Null=>out.push_str("null"),Value::Bool(b)=>out.push_str(if *b{"true"}else{"false"}),Value::I64(n)=>out.push_str(&n.to_string()),Value::U64(n)=>out.push_str(&n.to_string()),
        Value::F64(n)=>{if !n.is_finite(){return Err(Error{offset:0,message:"nonfinite number"})}let mut text=n.to_string();if !text.contains(['.','e','E']){text.push_str(".0")};out.push_str(&text)},
        Value::String(s)=>write_string(s,out),Value::Array(a)=>{out.push('[');for(i,v)in a.iter().enumerate(){if i>0{out.push(',')}write_value(v,out,depth+1)?}out.push(']')},
        Value::Object(o)=>{out.push('{');for(i,(k,v))in o.iter().enumerate(){if i>0{out.push(',')}write_string(k,out);out.push(':');write_value(v,out,depth+1)?}out.push('}')},
    }Ok(())
}
fn write_string(s:&str,out:&mut String){out.push('"');for c in s.chars(){match c{'"'=>out.push_str("\\\""),'\\'=>out.push_str("\\\\"),'\n'=>out.push_str("\\n"),'\r'=>out.push_str("\\r"),'\t'=>out.push_str("\\t"),'\u{8}'=>out.push_str("\\b"),'\u{c}'=>out.push_str("\\f"),c if c<='\u{1f}'=>out.push_str(&format!("\\u{:04x}",c as u32)),c=>out.push(c)}}out.push('"')}
#[cfg(test)] mod tests {use super::*;
#[test]fn valid_roundtrip(){for s in [r#"null"#,r#"[1,-3,0.5,1e3,-0,18446744073709551615]"#,r#"{"z":true,"a":"héllo\n\uD83D\uDE00"}"#]{let a=from_slice(s.as_bytes()).unwrap();assert_eq!(from_slice(to_string(&a).unwrap().as_bytes()).unwrap(),a)}}
#[test]fn rejects_invalid(){for s in ["01","1.","1e","[1,]","{\"a\":1,}","\"\\uD800\"","\"\\uDE00\"","true false","1e9999"]{assert!(from_slice(s.as_bytes()).is_err(),"{s}")}}
#[test]fn duplicate_keys_last_win(){let a=from_slice(br#"{"a":1,"a":2}"#).unwrap();assert_eq!(a.get("a"),Some(&Value::U64(2)))}
}
