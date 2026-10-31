import unittest
import os
import tempfile
from pathlib import Path
from desktop import acquire_instance_lock, launch_bounds, resized_bounds


class LaunchPositionTest(unittest.TestCase):
    def test_borderless_resize_keeps_opposite_corner_anchored(self):
        start = dict(x=2566, y=582, width=400, height=620)
        bounds = resized_bounds(start, 500, 500, 'nw')
        self.assertEqual(bounds['width'], 320)
        self.assertEqual(bounds['height'], 380)
        self.assertEqual(bounds['x'] + bounds['width'], start['x'] + start['width'])
        self.assertEqual(bounds['y'] + bounds['height'], start['y'] + start['height'])

    def test_borderless_resize_rejects_unknown_edges(self):
        with self.assertRaises(ValueError):
            resized_bounds(dict(x=0, y=0, width=400, height=620), 10, 10, 'invalid')

    @unittest.skipUnless(os.name == 'nt', 'Windows instance lock')
    def test_only_one_desktop_instance_can_hold_the_lock(self):
        work = Path(__file__).resolve().parents[1] / 'work'
        work.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=work) as folder:
            first = acquire_instance_lock(folder)
            self.assertIsNotNone(first)
            try:
                self.assertIsNone(acquire_instance_lock(folder))
            finally:
                first.close()
            second = acquire_instance_lock(folder)
            self.assertIsNotNone(second)
            second.close()

    def test_portrait_display_with_negative_origin(self):
        screens = [dict(left=0, top=0, right=2560, bottom=1400, primary=True),
                   dict(left=2560, top=-662, right=3640, bottom=1218, primary=False)]
        bounds = launch_bounds(screens)
        self.assertEqual(bounds, dict(x=2566, y=582, width=400, height=620))

    def test_single_small_screen_clamps_both_modes_to_work_area(self):
        screen = dict(left=-800, top=0, right=0, bottom=560, primary=True)
        for compact in (True, False):
            bounds = launch_bounds([screen], compact)
            self.assertGreaterEqual(bounds['x'], screen['left'])
            self.assertGreaterEqual(bounds['y'], screen['top'])
            self.assertLessEqual(bounds['x'] + bounds['width'], screen['right'])
            self.assertLessEqual(bounds['y'] + bounds['height'], screen['bottom'])


if __name__ == '__main__':
    unittest.main()
