How the people in the "rave" visual were made. Needs Blender as a Python module (`pip install bpy scikit-image scipy opencv-python-headless`) and ImageMagick.
Working files go to `/tmp/hu`, so copy these scripts there first.

- `human.py`, `crowd.py`: bodies, clothes, hair and moves; `all.sh` draws all 14 people
- `atlas.py`: puts them on the two sheets in `crates/lamp-shelf/src/viz/crowd`
