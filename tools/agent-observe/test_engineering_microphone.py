import io
import unittest
import numpy as np
from engineering_microphone import Segmenter, SAMPLES, consume_frames

def frame(level):return (np.ones(SAMPLES)*level*32767).astype('<i2').tobytes()
class Tests(unittest.TestCase):
 def test_segment_retains_preroll_and_delimits_on_silence(self):
  s=Segmenter(threshold=.1,onset_ms=40,silence_ms=60,preroll_ms=40)
  output=[]
  for x in [0,0,.3,.3,.3,0,0,0]:
   r=s.push(frame(x))
   if r:output.append(r)
  self.assertEqual(len(output),1);self.assertEqual(len(output[0]),6*SAMPLES*2)
 def test_noise_no_utterance(self):
  s=Segmenter(threshold=.1)
  self.assertTrue(all(s.push(frame(.01)) is None for _ in range(100)))
 def test_max_duration(self):
  s=Segmenter(threshold=.1,onset_ms=20,silence_ms=100,max_ms=100)
  self.assertEqual(sum(s.push(frame(.5)) is not None for _ in range(10)),2)
 def test_partial_stream_reads(self):
  class Short(io.BytesIO):
   def read(self,n=-1):return super().read(min(137,n))
  s=Segmenter(threshold=.1,onset_ms=20,silence_ms=40,preroll_ms=0)
  results=[];consume_frames(Short(frame(.3)+frame(.3)+frame(0)+frame(0)),s,results.append)
  self.assertEqual(len(results),1)
 def test_bad_inputs(self):
  for v in [-1,0,float('nan'),1]:
   with self.assertRaises(ValueError):Segmenter(threshold=v)
  with self.assertRaises(ValueError):Segmenter().push(b'bad')
if __name__=='__main__':unittest.main()
