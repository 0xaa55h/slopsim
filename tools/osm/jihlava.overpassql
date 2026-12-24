// Jihlava main station: track, switches, signals, platforms and the buildings beside them.
// Paste into https://overpass-turbo.eu and press Run. Export > "raw OSM data" (JSON) gives the
// file that tools/osm/import_station.py reads. Data (c) OpenStreetMap contributors, ODbL.
[out:json][timeout:60];
node["railway"="station"]["railway:ref"="342154"]->.station;
way["railway"="rail"](around.station:1500)->.track;
(
  .station;
  .track;
  node(w.track)["railway"];
  way["railway"="platform"](around.station:600);
  way["railway"="turntable"](around.station:1300);
  way["building"](around.track:40)(around.station:900);
);
out body;
>;
out skel qt;
