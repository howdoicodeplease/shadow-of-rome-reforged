# Controller pictures

`build.py` makes `app/reforged/assets/controllers/*.png` and the button
positions in `app/reforged/src/pad/art.rs` (printed to `anchors.json`).

Sources (see `app/reforged/assets/controllers/CREDITS.txt` for licences):

- https://github.com/daidr/dualsense-tester `design/dualsense.svg`,
  `design/dualsenseEdge.svg`, `design/dualshock.svg`
- https://github.com/sidschingis/open-joystick-display
  `app/themes/ojd-microsoft-xbox/images/xbo.svg`,
  `app/themes/ojd-nintendo-switch/images/pro-gray.svg`

Put those five files in one folder, named dualsense.svg, dualsenseEdge.svg,
dualshock.svg, ojd-xbo.svg and switchpro.svg, then run `python3 build.py <out folder> <source folder>` (needs cairosvg, Pillow, lxml
and svgelements). Copy the PNGs over, and paste the anchors into art.rs.
