import math,unittest
from engineering_intent_bridge import Bridge,parse_transcript

class NailerTests(unittest.TestCase):
 def test_explicit_nail_length_transcripts(self):
  for text,want in [('Set the nail length to 88.9mm',{'action':'set_nailer_length','value':88.9,'unit':'mm'}),
                    ('change maximum fastener length to 3.5 inches',{'action':'set_nailer_length','value':3.5,'unit':'in'})]:
   with self.subTest(text=text):self.assertEqual(parse_transcript(text),want)
  for text in ['increase nail length','set nail length to 2 or 3 inches','set nail length to 80 kg','set nail length to 2 inches and delete model']:
   with self.subTest(text=text),self.assertRaises(ValueError):parse_transcript(text)
 def test_invalid_values_refuse_before_calls(self):
  b=Bridge.__new__(Bridge);b.pinned_document=None;calls=[];b.call=lambda *args: calls.append(args)
  for value,unit in [(True,'mm'),(math.nan,'mm'),(math.inf,'in'),(10**1000,'mm'),(50,'mm'),(90,'mm'),(3,'kg')]:
   with self.subTest(value=str(value)[:20],unit=unit),self.assertRaises(ValueError):b.act({'action':'set_nailer_length','value':value,'unit':unit})
  self.assertEqual(calls,[])
if __name__=='__main__':unittest.main()
