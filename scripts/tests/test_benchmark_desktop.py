import sys
import unittest
from unittest.mock import Mock


@unittest.skipUnless(sys.platform == "darwin", "macOS desktop benchmark")
class PlaybackTraceTests(unittest.TestCase):
    def test_interrupted_playback_is_distinct_from_a_frozen_frame(self):
        from scripts.benchmark_desktop import frames

        log = Mock()
        log.read_bytes.return_value = b"TRANSPORT Playing command 0.000\nFRAME 2.1 500000\nFRAME "
        self.assertEqual(frames(log), [(2.1, 0.5)])
        for event in (b"Paused remote-pause", b"Stopped tick"):
            log.read_bytes.return_value = b"FRAME 2.1 500000\nTRANSPORT " + event + b" 2.100\n"
            with self.assertRaisesRegex(RuntimeError, "Playback interrupted: TRANSPORT " + event.decode()):
                frames(log)
