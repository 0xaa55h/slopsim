# Locomotives

Requested 2026-12-22: a true to scale model of class 362 "Eso" that can be put on track.

- **Size:** 1 unit is 1 m. 16.8 m over buffers, 2.94 m wide, 4.625 m high with pantographs
  down, pivots 8.3 m and bogie axles 3.2 m apart (Czech and German Wikipedia, loco-info.com).
- **Shape:** measured on a side view of 162 114, which has the same body, with the bogie
  marks 8.3 m apart as the scale. The left side has the long panel, the right one portholes.
- **Model:** built in code, without textures. The meshes are shared by all locomotives.
  Each bogie stands on its own spot of track. The rear pantograph is up where there is wire.
- **Liveries:** original blue and yellow (362 078-8), České dráhy corporate blue and white (362 057-2),
  RegioJet yellow under a grey roof (362 219-8, repainted 2026-12-28 after a photograph: no grey on the walls, dark red
  pantographs, no number on the ends).
- **Placing:** L, then click. R turns it. Not over switches, track ends or another locomotive.
- Track under a locomotive cannot be removed. Undo takes back locomotives placed last first.
- A standing locomotive occupies its track, so signals into it show stop. Routes stay set.
- **Sound:** `assets/sounds/eso_362.wav`, 22.25 s of setting off and a 10.75 s part that repeats by the
  loop points in the file. One per train, made by `sound` from its speed: quieter when it
  keeps speed, more so when it brakes, silent when it stands. Heard from above the middle of
  the view, or from the camera in the film view.
- Driving and trains of several vehicles: `2026-12-22-trains-design.md`.

## Coach Bpee237

Requested 2026-12-23, after atlasvozu.cz and three photographs.

- **Published:** 24.5 m over buffers, pivots 17.2 m, 43 t empty, 160 km/h, 78 seats in second class.
  The bogie is marked 2.50 m between axles.
- **Measured on the photographs:** windows, doors, stripes, boxes under the floor.
- **Assumed:** 2.82 m wide, 4.05 m high, wheels of 0.92 m. No source was found for these.
- **Look:** 61 54 20-70 019 with a dark blue roof and a white line below it. The toilet windows are on
  the left only, seen in the direction of the front.
- **Model:** `vehicles/coach/`. What it shares with class 362 (bogies on their own spots of track, lettering,
  the logo) is in `VehicleModel` and `ModelBuilder`.
- It has no power, so a train of coaches alone cannot be sent anywhere.

## Class 754 "Brejlovec"

Requested 2026-12-23, after the maker's drawing and two photographs (754 045-3 and a model of 754 046-1).

- **From the drawing:** 16.54 m over buffers, frame 15.26 m, pivots 9 m and axles 2.4 m apart, 2.95 m wide,
  4.3 m high. Windows, louvres and portholes are measured on it.
- **From Wikipedia:** 100 km/h, 1460 kW of which 1325 kW drive the train while it is not heated, 74.4 t.
  The game uses 1325 kW. For the pull the Czech page says 215 kN and the English one 180 kN; the game uses 215 kN.
- **Liveries:** České dráhy corporate as on 754 045-3; white cabs with slanted dark blue as on 754 046-1.
- It is silent, as there is no recording of one. It needs no catenary.

## Class 384 "Vectron"

Requested 2026-12-23, after a photograph of 384 004-8.

- **Published** (Siemens data sheet "Vectron 230 km/h", MORS-T10070-02-7600): 18.98 m over buffers, 3.012 m wide over
  the handrails, 4.248 m high with pantographs down, pivots 9.5 m and bogie axles 3 m apart, wheels of 1.25 m, 90 t,
  6400 kW, 320 kN, 230 km/h.
- **Measured on photographs:** the side on 384 022 (almost square to the camera; the pivots are the scale), the end on
  384 023 (the buffers, 1.75 m apart, are the scale). Both from Wikimedia Commons, used only for measuring.
- **Assumed:** the outline seen from above (how the cab narrows), and what the equipment on the roof and under the floor is.
- **More liveries** (requested 2026-12-24, after two pictures): `Cities` as on 193 294, dark blue, white and light blue with
  the skylines of Praha, Dresden, Berlin and Hamburg, and `DbSchenker`, all red as on 5 170 021. They are the same locomotive
  for the game; the real 193 goes 200 km/h, and the real 5 170 goes 160 km/h under 3 kV only.
  The slogan and skylines (`assets/icons/vectron_slogan.svg`, `assets/icons/vectron_cities.svg`) are traced from the side of the picture,
  straightened by its doors and frame, so both are placed by its measures. `assets/icons/db_logo.svg` is drawn by hand.
  The number on the frame of 193 294 is assumed, as the picture has one of another locomotive there.
- **ČD Cargo** (requested 2026-12-28, after a picture of 383 001): two blues with a map of Europe and "across Europe" in six
  languages. The map (`assets/icons/vectron_map.svg`) is traced from the side of the picture, straightened like the one
  above. The last digits of the number and the end are assumed, as the picture does not show them clearly.
- **Livery of 384:** on both sides the stripes run to the right of someone looking at the side, so to the front on the right
  side and to the rear on the left one. Stripes are part of the mesh. The big logo inverts the stripes it crosses, so it
  is a picture, `assets/icons/cd_logo_striped.png`, made by `tools/draw_vectron_logo.py`.
- **Model:** `vehicles/vectron`. Places on the shell are given by a height and one number around it (along the wall, around
  the corner, across the end), so paint follows the cab. Four pantographs; under a wire the outer one at the rear is up.
- It is silent, as there is no recording of one. Speed boards go to 200 km/h, so it cannot yet use its 230 km/h where
  one stands.

## Class 388 "Traxx"

Requested 2026-12-28, after pictures of 388 001 (ČD Cargo), 388 204 (RegioJet) and 388 015.

- **Published** (Akiem data sheet "BR 188 TRAXX MS3"): 18.9 m over buffers, 90 t, 6000 kW under AC and 3 kV, 320 kN, 160 km/h.
- **Measured on the drawing in the data sheet,** with the length as the scale: outline from the side, pivots 10.44 m and
  axles 2.6 m apart, wheels of 1.25 m, doors, windows, rails. The side of 388 015 agrees with it.
- **Measured on the photographs,** straightened by the doors and the edges of the wall: stripes, logos, colours.
- **Assumed:** the outline seen from above, 2.94 m between the walls, and what is on the roof and under the floor. Both sides
  are painted alike. RegioJet's 388 has the same data as the one of ČD Cargo.
- **Model:** `vehicles/traxx`. The way places on the shell are given is shared with the Vectron (`cab_shell.rs`), and so are
  pantographs, bogies, buffers and ploughs (`electric_parts.rs`). It is silent, as there is no recording of one.

## Coach Bmpz885 (ComfortJet)

Requested 2026-12-23, after a photograph of 73 54 20-90 307-3 (vagonweb.cz).

- **Published** (Siemens data sheet "Viaggio Comfort", class Bmpz1): 26.5 m over couplings, body 25.98 m, 2.825 m wide,
  4.05 m high, pivots 19 m and bogie axles 2.5 m apart, wheels of 0.92 m, 49.5 t, 80 seats, 230 km/h.
- **Measured on the photograph,** straightened by its four axles and the roof: windows, doors, stripes, skirts, lettering.
- **Assumed:** that Bmpz885 is the data sheet's Bmpz1, that the other side looks the same, and the ends, which the
  photograph hides. Buffers are kept, so that it can be coupled to any vehicle.
- **Colours** are sampled from the photograph, brighter than on Bpee237.
- **Model:** `vehicles/comfort_jet/mod.rs`. The pictures `express_*` show both vehicles.

## Control car Afmpz (ComfortJet)

Requested 2026-12-28, after a drawing and a photograph of 80-90 010-0.

- **Published** (Siemens data sheet of the ComfortJet): 26.85 m over couplings, body 26.409 m, pivots 19 m and axles 2.5 m apart,
  53.9 t, 230 km/h. First class with 44 seats (presentation of the ComfortJet by České dráhy, 2024).
- **Measured on the type drawing** in that presentation: windows, doors, skirts, roof, the outline of the cab and the edges of
  its colours. The front and its details are from the photograph.
- **Assumed:** that the bogie is that of Bmpz885, that the other side is a mirror image, the numbers of the seats on the doors, and
  the inside of the cab.
- It has a cab at its front only, which matters for the speed of shunting. Behind it are ordinary coaches, or an engine that
  pushes.
- **Model:** `vehicles/comfort_jet/control_car.rs`; the doors, windows, skirts, rear end and bogies are those of Bmpz885. The
  pictures `coach_control*` and `coach_jet` show it.

## Coaches Bdmpee233 and Bmee248

Requested 2026-12-28, after photographs of Bdmpee233 and one of a scale model of 51 54 21-70 058-1 in green.

- **Published** (atlasvozu.cz): both 26.4 m long, pivots 19 m and axles 2.6 m apart, 160 km/h. Bdmpee233 has 44 t, 80 seats and room
  for 4 bicycles; Bmee248, from which it was rebuilt, has 40 t and 66 seats in compartments.
- **Measured:** windows and doors of Bdmpee233 on its seating plan, heights and signs on the photographs; Bmee248 on the
  photograph of the model.
- **Assumed:** the equipment under the floor, the number of Bdmpee233, and that both sides look the same. In truth only one side of
  Bmee248 has the windows of compartments and the other one those of the corridor.
- **Model:** `vehicles/coach/`, which Bpee237 shares. What differs between coaches is in `looks.rs`. The pictures
  `coach_bicycles*` and `coach_green*` show them.

## Coaches Bpmz and Avmz (RegioJet)

Requested 2026-12-28, after two photographs. Avmz is to look like Bpmz with the signs of the first class.

- **From the photograph:** the coach is marked 61 81 28-90 039-5 Bmpz. The game calls the type Bpmz, as it was requested, but
  writes on the wall what the photograph shows. Avmz has no number, as none was found.
- **Published** (atlasvozu.cz, similar coaches of RegioJet from Austria): 26.4 m long, pivots 19 m apart, 200 km/h. Mass and seats are
  taken from the most similar ones: 48 t of Bmz with 80 seats of Bmpz 20-90, and 47 t with 48 seats of Ampz.
- **Measured on the photographs,** straightened by the sixteen windows and both ends.
- **Assumed:** that the bogies are those of Bpee237 and that both sides look the same.
- **Model:** `vehicles/coach/`. The pictures `coach_regiojet*`, `coach_first*` and `coach_train` show them.

## Class 163 "Peršing"

Requested 2026-12-24: the same model as class 362, but for one voltage only.

- **Published** (Czech Wikipedia): the body of class 363 without the part for 25 kV, 3 kV only, 120 km/h, 3480 kW, 85 t.
  For the pull the page gives 300 and 285 kN; the game uses 285 kN.
- **Liveries:** České dráhy corporate as on 163 029-2, green and cream as on 163 048-2 (photographs on Wikimedia Commons).
- It is `vehicles/class_362.rs` with two more paints, and uses the recording of class 362.

## Freight wagons Eas-u and Rmms

Requested 2026-12-24, after photographs of 31 54 5958 691-5 (ČD Cargo) and 33 54 3959 009-2 (ELZEL).

- **From their lettering:** Eas-u 14.04 m over buffers, 21.96 t, 72 m³; Rmms 14.60 m, pivots 9 m apart, 12.6 m to load,
  20.26 t. Both may go 120 km/h empty, which they always are.
- **Published** (data sheet of Srbija Kargo for Eas 595/596): 14.04 m, pivots 9 m and outer axles 10.8 m apart, so the
  bogie has its axles 1.8 m apart.
- **Measured on the photographs,** with the four axles as the scale: ribs, doors, stanchions, boards, heights.
- **Assumed:** the ends, the brake gear under the floor, that the other side looks the same, and the inside of Eas-u.
- **Model:** `vehicles/open_wagon.rs` and `flat_wagon.rs`; bogie, buffers, hooks and hand wheel are shared in `freight_parts.rs`.
  The pictures `freight_*` show them and the two liveries.

## Freight wagons Habbillns, Sgnss and Zacns

Requested 2026-12-28, after dimensioned drawings and pictures.

- **From the drawings:** Habbillns 23.264 m over buffers, pivots 17.724 m, 4.275 m high; Sgnss 19.64 m, pivots 14.2 m, deck at
  1.155 m, places of the pins; Zacns 16.4 m, pivots 11.36 m, 4.285 m high, tank of 3 m by 14.46 m that slopes by 1 degree. All
  have axles 1.8 m apart and wheels of 0.92 m, so they share the bogie of Eas-u and Rmms.
- **From the pictures:** colours, logos and where the lettering is: Habbillns 278 0 001-8 of České dráhy, Sgnss 4575 062-0 and Zacns
  of ČD Cargo.
- **Mass** is that of others of the same type: 27.5 t (DB Cargo, Habbillns 353), 20 t (VTG, Sgns(s) 60') and 22.5 t (VTG, Zans of
  98 m³). The loads of 55 t of chipboard, 45 t of containers and 65 t of diesel oil are assumed.
- **Assumed:** 2.92 m of width of Habbillns, the ends, the gear under the floor, that both sides are painted alike, and
  the number of Zacns, which cannot be read in the picture.
- **Loads:** Sgnss carries a cooled container of 20 feet and one of 40 feet, both 2.896 m high as their codes say. A load in
  Habbillns or Zacns cannot be seen, so only their mass and the text about the wagon change.
- **Model:** `vehicles/covered_wagon.rs`, `container_wagon.rs` and `tank_wagon.rs`. The pictures `goods_*` show them.

## Class 742 "Kocour" and its rebuild 742.7

Requested 2026-12-24, after a drawing, a photograph of 742 107-6 and one of a rebuilt 742.7.

- **From the drawing:** 13.58 m over buffers, frame 12.3 m, pivots 6.7 m and axles 2.4 m apart, wheels of 1 m; hood, cab,
  windows, louvres, steps and railings are measured on it. Widths and colours are from the photograph.
- **From Czech Wikipedia:** 883 kW, 64 t, 90 km/h, 192 kN. For 742.7 it gives 100 km/h, and railmarket.com 1000 kW.
- **742.7** has another body (low hood, tower cab), so it is a model and a class of its own, `vehicles/class_742_rebuilt.rs`. It is
  measured on one photograph with the axles as the scale. Mass and pull are assumed to be those of 742, as is its number:
  the one on the photograph cannot be read.
- They are silent, as there is no recording of one, and need no catenary.

## Classes 111 and 210 "Žehlička"

Requested 2026-12-24, after a drawing and photographs of 210 047-7 and S 458.0044.

- **From the drawing:** 14.4 m over buffers, frame 13.16 m, pivots 6.3 m and axles 2.8 m apart, wheels of 1.05 m; all of
  the side is measured on it.
- **From Czech Wikipedia:** 210 is 880 kW, 72 t, 80 km/h, 164 kN, 25 kV; 111 is 872 kW, 70.4 t, 80 km/h, 188 kN, 3 kV.
- **Model:** `vehicles/class_210.rs` for both. 111 is assumed to look the same but for its number, as there was no picture of one.

## Cabs in the middle

`cab_of` tells what the driver sees, also going backwards. Locomotives with a cab at each end use the same shape for
both; 742 and 742.7 use the one cab seen the other way (`CabShape::reversed`), and a cab in the middle is its own reverse.
Bogies, end gear, louvres and railings of the shunters are shared in `shunter_parts.rs`. The pictures `shunter_*` show them.

## Railcar 810, trailer 010 and the units "Regionova"

Requested 2026-12-24, after drawings of 810, 010 and 814 + 914 and photographs of 810 477-0 and 814 202-8.

- **From the drawings:** 810 and 010 are 13.97 m over buffers with a body of 13.103 m, 814 + 914 is 28.44 m; all axles are 8 m
  apart. Windows, doors and ends are measured on them. The axles of 814 and 914 are drawn in the middle of each car, 12 cm off.
- **The photograph of 814 202-8 shows a Trio**, not the two-car unit of the drawing, so there are both. Its middle car 014 is
  measured on the photograph; with it the unit is 42.41 m long, as published.
- **From Czech Wikipedia:** 810 is 155 kW, 20 t, 80 km/h, 29 kN; 814 + 914 is 242 kW and 39.6 t, the Trio 2 x 242 kW and
  62.3 t, both 80 km/h. 010 is 15 t and 80 km/h (atlasvozu.cz).
- **Assumed:** how the mass of a unit is shared among its cars, the pull of a motor car of the units (33 kN, what one axle can
  put on the rail), the livery and lamps of 010, the paint of 914 (like 014), and all numbers but 810 477-0 and 814 202-8.
- **Model:** `RailcarShell` is the shape shared by both (arched roof, bowed and leaning ends, axles, bellows).

### Units

Cars of a unit are ordinary vehicles whose type has a fixed joint ahead or behind (`is_joined_ahead`, `is_joined_behind`). Two cars
whose joints meet (`Car::is_joined_to`) cannot be uncoupled and show no coupling to click. `ALL_VEHICLES` is what the planner offers;
a unit is offered as its first car, and `unit` lists all of them, which are added and removed together. `every_vehicle` has the
other cars as well and is what saved games are read with. The pictures `railcar_*` show them.
