How the people in the "rave" visual were made. Needs Blender as a Python module (`pip install bpy scikit-image scipy opencv-python-headless`) and ImageMagick.
Working files go to `/tmp/hu`, so copy these scripts there first.

- `human.py`, `crowd.py`: bodies, clothes, hair and moves; `all.sh` draws all 16 people
- `atlas.py`: puts them on the two sheets in `crates/lamp-shelf/src/viz/crowd`
- `gig.py`: the same people when a band plays: headbangers, the pit, somebody carried overhead, and the band with its instruments. `gig.py b0 p3 s1` draws rows, `gig.py -q b0` a rough one to look at; `gig_atlas.py` puts them on their three sheets
- `nights.py`: everybody for the other nights: rap (`r*`, `t*`), khaleeji (`g*`, `a*`), disco (`d*`), pop (`k*`) and hardbass (`h*`), with what they wear and hold. Same use as `gig.py`; `nights_atlas.py` puts them on their seven sheets
- `muscle.py`: the car in the rap night, out of formulas, twice: how everything but its paint catches the light, and how the paint does, so it can be any colour. `ride.py` puts both on a sheet
- `more.py`: the techno room (`u*`), the orchestra (`c*`), the jazz club (`l*`) and the wedding (`w*`), same use as `nights.py`. `muscle.py round`: the car from forty sides, for the car meet. `piano.py`: the grand piano. `turnsheet.py car piano` puts those two on their sheets, after `nights_atlas.py`

`dusk.py` lights the drift's desert again for the night (`viz/drift/night.jpg` out of `viz/drift/pano.jpg`): where the parked cars' lamps are is written in it by hand.
