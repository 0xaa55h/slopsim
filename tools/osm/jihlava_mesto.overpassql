// Jihlava's main station, Jihlava město and the line between them: track, switches, signals and platforms.
// Paste into https://overpass-turbo.eu and press Run. Export > "raw OSM data" (JSON) gives the
// file that tools/osm/import_station.py reads as jihlava_mesto. Data (c) OpenStreetMap contributors, ODbL.
[out:json][timeout:90][bbox:49.39124,15.56381,49.42720,15.61903];
way["railway"="rail"]->.track;
(
  .track;
  node(w.track)["railway"];
  node["railway"~"^(station|halt|junction|service_station)$"];
  way["railway"="platform"];
  way["railway"="turntable"];
  way["building"="train_station"];
);
out body;
>;
out skel qt;
