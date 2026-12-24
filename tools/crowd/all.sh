cd /tmp/hu; rm -f out/*
(for k in j0 j1 j2 j3 j4 j5 j6; do python3 crowd.py $k; done > a.log 2>&1) &
(for k in j7 c0 c1 c2 c3 c4 c5 c6 c7; do python3 crowd.py $k; done > b.log 2>&1) &
wait; echo done > all.done
