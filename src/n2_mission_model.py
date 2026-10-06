"""N2 - lietotāja modelis un lietotāju klases.

Projekts: Adaptivs misiju komandu konstruktors bezpilota zemes robotiem.

Palaisana no projekta saknes:
    python3 src/n2_mission_model.py
    python3 src/n2_mission_model.py --generate

Izmanto tikai Python standarta biblioteku.
"""

import csv
import math
import random
import sys
from collections import defaultdict
from pathlib import Path

SEED = 19
BASE_DIR = Path(__file__).resolve().parent.parent
DATA_FILE = BASE_DIR / "data" / "n2_mission_log.csv"

# Sintetisko lietotaju grupu uzvedibas parametri vienai misijai.
# time_s      - videjais misijas izveides laiks sekundes
# p_error     - varbutiba, ka misija rada sintaktisku/semantisku kludu
# p_template  - varbutiba izmantot ieteikto/saglabato sablonu
# p_help      - varbutiba atvert palidzibu
# p_complex   - varbutiba izveidot misiju ar AND/OR vai ligzdotu nosacijumu
GENERATE_GROUPS = {
    "iesacejs": dict(n=12, time_s=105, p_error=0.34, p_template=0.08, p_help=0.42, p_complex=0.12),
    "pieredzejis": dict(n=12, time_s=45, p_error=0.07, p_template=0.68, p_help=0.04, p_complex=0.22),
    "testa_inzenieris": dict(n=12, time_s=72, p_error=0.14, p_template=0.16, p_help=0.07, p_complex=0.86),
}
SESSIONS_PER_USER = 4

# Pazimes: (pilns nosaukums, isais nosaukums, virziens)
# Virziens +1 = liela vertiba parasti nozime lielaku prasmi/pieredzi,
# -1 = liela vertiba parasti nozime mazaku prasmi/pieredzi,
# 0 = vertiba galvenokart raksturo darba stilu, nevis prasmes limeni.
FEATURES = [
    ("Videjais misijas izveides laiks, s", "laiks", -1),
    ("Kludas uz 10 misijam", "kludas", -1),
    ("Sablonu izmantosana, %", "sabloni", +1),
    ("Palidzibas atversana uz 10 misijam", "palidziba", -1),
    ("Sarezgitaku misiju ipatsvars, %", "sarezgitiba", 0),
]

# Prototipi normalizetaja pazimju telpa: [laiks, kludas, sabloni, palidziba, sarezgitiba]
STEREOTYPES = {
    "Iesācējs": [1.00, 1.00, 0.00, 1.00, 0.00],
    "Pieredzējis operators": [0.05, 0.05, 0.90, 0.03, 0.10],
    "Testēšanas inženieris": [0.35, 0.20, 0.30, 0.08, 0.75],
}


def clamp(v, lo, hi):
    return max(lo, min(hi, v))


def generate_log(path: Path, seed=SEED):
    """Generē atkārtojamu sintētisko žurnālu ar 36 lietotājiem un 4 sesijām katram."""
    rnd = random.Random(seed)
    rows = []
    uid = 0
    for group_name, g in GENERATE_GROUPS.items():
        for _ in range(g["n"]):
            uid += 1
            user = f"U{uid:02d}"
            ts = 1_799_000_000 + uid * 100_000

            # Individuāla novirze - grupas daļēji pārklājas.
            ind = {
                "time_s": g["time_s"] * rnd.uniform(0.72, 1.28),
                "p_error": clamp(g["p_error"] * rnd.uniform(0.55, 1.45), 0.01, 0.75),
                "p_template": clamp(g["p_template"] * rnd.uniform(0.55, 1.45), 0.0, 0.95),
                "p_help": clamp(g["p_help"] * rnd.uniform(0.55, 1.45), 0.0, 0.90),
                "p_complex": clamp(g["p_complex"] * rnd.uniform(0.65, 1.35), 0.02, 0.95),
            }
            # Iesācēji parasti mācās ātrāk; citi - lēnāk.
            if group_name == "iesacejs":
                learn_rate = rnd.uniform(0.04, 0.11)
            else:
                learn_rate = rnd.uniform(0.01, 0.05)

            for s in range(1, SESSIONS_PER_USER + 1):
                session = f"{user}_S{s}"
                learn = 1 - learn_rate * (s - 1)
                missions = rnd.randint(8, 13)
                for _m in range(missions):
                    ts += rnd.randint(40, 180)

                    # Mission_start ļauj žurnālam būt saprotamam arī ārpus pazīmju aprēķina.
                    rows.append((user, session, ts, "mission_start", 1))

                    # Komandu secību notikumi - N1 novērošanas idejas turpinājums.
                    command_count = rnd.randint(4, 10)
                    for _c in range(command_count):
                        ts += rnd.randint(2, 12)
                        rows.append((user, session, ts, "command_added", 1))

                    if rnd.random() < ind["p_help"] * learn:
                        ts += 1
                        rows.append((user, session, ts, "help_open", 1))

                    if rnd.random() < ind["p_template"]:
                        ts += 1
                        rows.append((user, session, ts, "template_used", 1))
                    elif rnd.random() < 0.20:
                        # Reizēm piedāvājums tiek noraidīts; tas saglabā N1 feedback notikumu.
                        ts += 1
                        rows.append((user, session, ts, "suggestion_rejected", 1))

                    if rnd.random() < ind["p_complex"]:
                        ts += 1
                        rows.append((user, session, ts, "complex_mission", 1))

                    if rnd.random() < ind["p_error"] * learn:
                        ts += 1
                        kind = "syntax_error" if rnd.random() < 0.62 else "semantic_error"
                        rows.append((user, session, ts, kind, 1))

                    # Misijas izveides laiks samazinās ar praksi, bet ir troksnis.
                    t = rnd.gauss(ind["time_s"] * learn, ind["time_s"] * 0.18)
                    t = max(18.0, t)
                    ts += int(max(1, t / 4))
                    rows.append((user, session, ts, "mission_saved", round(t, 1)))

    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["user_id", "session_id", "timestamp", "event_type", "value"])
        w.writerows(rows)
    return len(rows)


def read_log(path: Path):
    with path.open(encoding="utf-8") as f:
        return list(csv.DictReader(f))


def compute_features(events):
    """Aprēķina piecas N2 pazīmes no viena lietotāja vai sesijas notikumiem."""
    mission_times = [float(e["value"]) for e in events if e["event_type"] == "mission_saved"]
    n = len(mission_times) or 1
    cnt = defaultdict(int)
    for e in events:
        cnt[e["event_type"]] += 1
    return [
        sum(mission_times) / n,
        10 * (cnt["syntax_error"] + cnt["semantic_error"]) / n,
        100 * cnt["template_used"] / n,
        10 * cnt["help_open"] / n,
        100 * cnt["complex_mission"] / n,
    ]


def features_by_user(log):
    per_user = defaultdict(list)
    for e in log:
        per_user[e["user_id"]].append(e)
    return {u: compute_features(ev) for u, ev in sorted(per_user.items())}


def features_by_session(log, user):
    per_session = defaultdict(list)
    for e in log:
        if e["user_id"] == user:
            per_session[e["session_id"]].append(e)
    return [compute_features(per_session[s]) for s in sorted(per_session)]


def minmax_params(vectors):
    cols = list(zip(*vectors))
    return [min(c) for c in cols], [max(c) for c in cols]


def normalize(x, mins, maxs):
    out = []
    for v, lo, hi in zip(x, mins, maxs):
        z = (v - lo) / (hi - lo) if hi > lo else 0.0
        out.append(clamp(z, 0.0, 1.0))
    return out


def dist(a, b):
    return math.sqrt(sum((x - y) ** 2 for x, y in zip(a, b)))


def nearest(x, centers):
    items = centers.items() if isinstance(centers, dict) else enumerate(centers)
    return min(((k, dist(x, c)) for k, c in items), key=lambda t: t[1])


def kmeans(points, k, rnd, max_iter=100):
    centers = [list(p) for p in rnd.sample(points, k)]
    labels = [-1] * len(points)
    for _ in range(max_iter):
        new_labels = [nearest(p, centers)[0] for p in points]
        if new_labels == labels:
            break
        labels = new_labels
        for j in range(k):
            members = [p for p, label in zip(points, labels) if label == j]
            if members:
                centers[j] = [sum(col) / len(members) for col in zip(*members)]
    inertia = sum(dist(p, centers[label]) ** 2 for p, label in zip(points, labels))
    return labels, centers, inertia


def best_kmeans(points, k, runs=20, seed=SEED):
    rnd = random.Random(seed + k * 100)
    results = [kmeans(points, k, rnd) for _ in range(runs)]
    return min(results, key=lambda r: r[2])


def silhouette(points, labels):
    k = max(labels) + 1
    scores = []
    for i, p in enumerate(points):
        own_distances = [dist(p, q) for j, q in enumerate(points) if labels[j] == labels[i] and j != i]
        if not own_distances:
            scores.append(0.0)
            continue
        a = sum(own_distances) / len(own_distances)
        other_avgs = []
        for c in range(k):
            if c == labels[i]:
                continue
            ds = [dist(p, q) for j, q in enumerate(points) if labels[j] == c]
            if ds:
                other_avgs.append(sum(ds) / len(ds))
        b = min(other_avgs)
        scores.append((b - a) / max(a, b) if max(a, b) else 0.0)
    return sum(scores) / len(scores)


def ema(values, alpha):
    m = values[0]
    out = [m]
    for x in values[1:]:
        m = alpha * x + (1 - alpha) * m
        out.append(m)
    return out


def hysteresis(session_vectors, centers, start, delta=0.1, n_required=2):
    """Klasi maina tikai, ja cita klase ir tuvāka par delta N sesijas pēc kārtas."""
    current = start
    candidate = None
    streak = 0
    history = []
    for x in session_vectors:
        best, d_best = nearest(x, centers)
        d_current = dist(x, centers[current])
        if best != current and d_best < d_current - delta:
            if best == candidate:
                streak += 1
            else:
                candidate = best
                streak = 1
            if streak >= n_required:
                current = best
                candidate = None
                streak = 0
        else:
            candidate = None
            streak = 0
        history.append((best, current, d_best, d_current))
    return history


def fmt(v, digits=2):
    return f"{v:.{digits}f}".replace(".", ",")


def print_table(header, rows):
    rows = [[str(c) for c in row] for row in rows]
    header = [str(c) for c in header]
    widths = [max(len(header[i]), *(len(row[i]) for row in rows)) for i in range(len(header))]
    def line(row):
        return "  ".join(cell.ljust(width) for cell, width in zip(row, widths))
    print(line(header))
    for row in rows:
        print(line(row))
    print()


def class_names_from_centers(centers):
    """Nosauc k-means centrus pēc tuvākā stereotipa, nepieļaujot dublikātus."""
    available = set(STEREOTYPES)
    names = {}
    # Vispirms piešķir pāri ar mazāko attālumu, pēc tam atlikušos.
    pairs = []
    for j, center in enumerate(centers):
        for name, proto in STEREOTYPES.items():
            pairs.append((dist(center, proto), j, name))
    for _, j, name in sorted(pairs):
        if j not in names and name in available:
            names[j] = name
            available.remove(name)
    return names


def make_test_users(rnd):
    # Fiksēti profili, lai atskaitē būtu jēgpilni robežgadījumi.
    specs = [
        ("T01", "iesacejs"),
        ("T02", "pieredzejis"),
        ("T03", "testa_inzenieris"),
        ("T04", "pieredzejis"),
        ("T05", "testa_inzenieris"),
    ]
    rows = []
    for tid, group in specs:
        g = GENERATE_GROUPS[group]
        n = 12
        time_s = max(18.0, rnd.gauss(g["time_s"], g["time_s"] * 0.14))
        errors = 10 * sum(rnd.random() < g["p_error"] for _ in range(n)) / n
        templates = 100 * sum(rnd.random() < g["p_template"] for _ in range(n)) / n
        help_open = 10 * sum(rnd.random() < g["p_help"] for _ in range(n)) / n
        complex_pct = 100 * sum(rnd.random() < g["p_complex"] for _ in range(n)) / n
        rows.append((tid, [time_s, errors, templates, help_open, complex_pct]))
    return rows


def main():
    if "--generate" in sys.argv or not DATA_FILE.exists():
        n = generate_log(DATA_FILE)
        print(f"Generets zurnals: {DATA_FILE} ({n} notikumi, seed={SEED})\n")

    log = read_log(DATA_FILE)
    feats = features_by_user(log)
    users = list(feats)
    sessions = sorted({e["session_id"] for e in log})
    print(f"Zurnals: {len(log)} notikumi, {len(users)} lietotaji, {len(sessions)} sesijas\n")

    short = [f[1] for f in FEATURES]
    print("== Pazimes (pirmie 5 lietotaji) ==")
    print_table(["U"] + short, [[u] + [fmt(v, 1) for v in feats[u]] for u in users[:5]])

    mins, maxs = minmax_params(list(feats.values()))
    print("== Min-max normalizacijas parametri ==")
    print_table(["pazime", "min", "max"], [[s, fmt(lo, 1), fmt(hi, 1)] for s, lo, hi in zip(short, mins, maxs)])

    X = {u: normalize(feats[u], mins, maxs) for u in users}
    points = [X[u] for u in users]

    print("== Stereotipu pieksirums ==")
    stereo = {u: nearest(X[u], STEREOTYPES)[0] for u in users}
    for name in STEREOTYPES:
        print(f"{name}: {sum(1 for c in stereo.values() if c == name)}")
    print()

    print("== k-vidējo: 20 palaišanas katram k ==")
    results = {}
    krows = []
    for k in (2, 3, 4):
        labels, centers, inertia = best_kmeans(points, k, runs=20)
        s = silhouette(points, labels)
        results[k] = (labels, centers, inertia, s)
        krows.append([k, fmt(s, 3), fmt(inertia, 2)])
    print_table(["k", "silueta koef.", "iekseja novirze"], krows)

    # N2 vajadzībām izvēlamies k=3, ja vien dati nav būtiski pretēji.
    k = 3
    labels, centers, inertia, sil = results[k]
    names = class_names_from_centers(centers)
    named_centers = {names[j]: centers[j] for j in range(k)}
    print(f"== Izveletas klases k={k} ==")
    class_rows = []
    for j in range(k):
        class_rows.append([names[j], labels.count(j)] + [fmt(v, 2) for v in centers[j]])
    print_table(["klase", "n"] + short, class_rows)

    km_class = {u: names[label] for u, label in zip(users, labels)}
    diff = [u for u in users if stereo[u] != km_class[u]]
    print("== Atšķiribas: stereotipi vs k-vidējo ==")
    print_table(["U", "stereotips", "k-vidējo"], [[u, stereo[u], km_class[u]] for u in diff] or [["nav", "", ""]])

    print("== 5 jaunu lietotaju klasifikacija ==")
    rnd = random.Random(SEED + 1000)
    test_rows = []
    for tid, raw in make_test_users(rnd):
        norm = normalize(raw, mins, maxs)
        cls, d = nearest(norm, named_centers)
        test_rows.append([tid] + [fmt(v, 1) for v in raw] + [cls, fmt(d, 2)])
    print_table(["T"] + short + ["klase", "attalums"], test_rows)

    # Atrodam lietotāju ar izteiktāko prasmju uzlabojumu kļūdu pazīmē.
    candidate = None
    best_drop = -1
    for u in users:
        sess = features_by_session(log, u)
        if len(sess) >= 4:
            drop = sess[0][1] - sess[-1][1]
            if drop > best_drop:
                candidate = u
                best_drop = drop
    ema_user = candidate or users[0]
    per_session = features_by_session(log, ema_user)
    errors = [s[1] for s in per_session]
    e3 = ema(errors, 0.3)
    e6 = ema(errors, 0.6)
    print(f"== EMA pazimei 'kludas', lietotajs {ema_user} ==")
    print_table(["sesija", "novērojums", "EMA a=0,3", "EMA a=0,6"], [
        [i + 1, fmt(obs, 2), fmt(a, 2), fmt(b, 2)]
        for i, (obs, a, b) in enumerate(zip(errors, e3, e6))
    ])

    # Histerēzes demonstrācijai izvēlamies lietotāju ar visvairāk tuvākās klases maiņām sesiju griezumā.
    def nearest_history(u):
        return [nearest(normalize(v, mins, maxs), named_centers)[0] for v in features_by_session(log, u)]

    def change_count(seq):
        return sum(a != b for a, b in zip(seq, seq[1:]))

    border_user = max(users, key=lambda u: change_count(nearest_history(u)))
    session_vectors = [normalize(v, mins, maxs) for v in features_by_session(log, border_user)]
    start = nearest(session_vectors[0], named_centers)[0]
    hist = hysteresis(session_vectors, named_centers, start, delta=0.1, n_required=2)
    print(f"== Histereze delta=0,1, N=2, lietotajs {border_user} ==")
    print_table(["sesija", "tuvaka klase", "pieskirta klase", "d_best", "d_current"], [
        [i + 1, best, assigned, fmt(db, 2), fmt(dc, 2)]
        for i, (best, assigned, db, dc) in enumerate(hist)
    ])


if __name__ == "__main__":
    main()
