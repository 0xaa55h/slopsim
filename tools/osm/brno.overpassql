// Brno: Židenice, the main and the lower station, Horní Heršpice and all track between them: track, switches, signals and platforms.
// Paste into https://overpass-turbo.eu and press Run. Export > "raw OSM data" (JSON) gives the
// file that tools/osm/import_station.py reads as brno. Data (c) OpenStreetMap contributors, ODbL.
[out:json][timeout:90][bbox:49.14990,16.56640,49.22180,16.67640];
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
