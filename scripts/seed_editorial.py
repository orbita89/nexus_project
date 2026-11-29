#!/usr/bin/env python3
"""Базовый контент: подборки редакции «Топ-10» и баннеры на разных страницах.

Через публичный API (ISR-сигналы и индексы обновляются как при ручной правке).
Повторный запуск не плодит дубли: коллекция ищется по slug, баннер — по title.

    python3 -I scripts/seed_editorial.py [--base http://localhost] [--login admin] [--password ...]
"""
import argparse
import json
import sys
import urllib.error
import urllib.request

COLLECTIONS = [
    {
        "slug": "top-10-avtorskoe-kino",
        "title": "Топ-10: авторское кино",
        "description": "Режиссёры со своим почерком: Линч, Тарантино, Коэны, Андерсон, Гондри. Кино, которое не спутать ни с чем.",
        "theme": "sci-fi", "accent_color": "#8b5cf6",
        "items": [
            ("mulholland-drive-2001", "Сон, распадающийся на глазах, — Линч в лучшей форме."),
            ("pulp-fiction-1994", "Рваная хронология и диалоги, разобранные на цитаты."),
            ("the-big-lebowski-1998", "Коэны и самый расслабленный герой в истории кино."),
            ("the-grand-budapest-hotel-2014", "Уэс Андерсон: симметрия, пастель и меланхолия."),
            ("eternal-sunshine-of-the-spotless-mind-2004", "Гондри и Кауфман стирают память — и не могут стереть любовь."),
            ("brazil-1985", "Антиутопия Гиллиама — бюрократия как кошмар."),
            ("her-2013", "Спайк Джонз о любви к голосу в наушнике."),
            ("fantastic-mr-fox-2009", "Покадровая анимация с характером Андерсона."),
            ("once-upon-a-time-in-hollywood-2019", "Тарантино переписывает 1969 год."),
            ("little-miss-sunshine-2006", "Американское инди о семье, которая едет на конкурс."),
        ],
    },
    {
        "slug": "top-10-amerikanskie-podrostkovye-komedii",
        "title": "Топ-10: американские подростковые комедии",
        "description": "Школа, колледж, первые вечеринки и первые глупости — классика жанра от 90-х до 2010-х.",
        "theme": "summer", "accent_color": "#f59e0b",
        "items": [
            ("american-pie-1999", "Эталон жанра и выпускной, который все запомнили."),
            ("superbad-2007", "Одна ночь, одна вечеринка и очень много проблем."),
            ("mean-girls-2004", "Школьная иерархия глазами новенькой. По средам носим розовое."),
            ("easy-a-2010", "Слух, который вышел из-под контроля."),
            ("billy-madison-1995", "Адам Сэндлер заново проходит школу — с первого класса."),
            ("dumb-and-dumber-1994", "Два друга и бесконечная дорога в Аспен."),
            ("wedding-crashers-2005", "Чужие свадьбы как образ жизни."),
            ("knocked-up-2007", "Взросление поневоле от Джадда Апатоу."),
            ("anchorman-the-legend-of-ron-burgundy-2004", "Уилл Феррелл и самый самоуверенный телеведущий."),
            ("big-mommas-house-2000", "Агент под прикрытием — в роли бабушки."),
        ],
    },
    {
        "slug": "top-10-dramy",
        "title": "Топ-10: драмы",
        "description": "Истории, после которых долго сидишь перед титрами. Лучшие драмы по версии редакции.",
        "theme": "default", "accent_color": "#0ea5e9",
        "items": [
            ("the-shawshank-redemption-1994", "Надежда — хорошая вещь, может быть, лучшая из всех."),
            ("schindlers-list-1993", "Спилберг о человеке, который спас больше тысячи жизней."),
            ("the-green-mile-1999", "Чудо в тюремном блоке смертников."),
            ("forrest-gump-1994", "Полвека американской истории глазами простодушного героя."),
            ("12-angry-men-1957", "Одна комната, двенадцать присяжных и одно сомнение."),
            ("once-upon-a-time-in-america-1984", "Леоне о дружбе, предательстве и времени."),
            ("american-beauty-1999", "Пригородная идиллия трещит по швам."),
            ("whiplash-2014", "Цена величия — барабанные палочки в крови."),
            ("fight-club-1999", "Бунт против потребления, вышедший из-под контроля."),
            ("the-departed-2006", "Скорсезе: двое крыс по разные стороны закона."),
        ],
    },
    {
        "slug": "top-10-filmy-o-lyubvi",
        "title": "Топ-10: фильмы о любви",
        "description": "От «Титаника» до «Ла-Ла Ленда» — истории любви, которые хочется пересматривать.",
        "theme": "romance", "accent_color": "#e11d48",
        "items": [
            ("titanic-1997", "Любовь сильнее айсберга."),
            ("the-notebook-2004", "История, которую читают вслух всю жизнь."),
            ("la-la-land-2016", "Мечты против любви — под джаз и звёзды Лос-Анджелеса."),
            ("before-sunrise-1995", "Одна ночь в Вене и разговор длиною в жизнь."),
            ("when-harry-met-sally-1989", "Могут ли мужчина и женщина быть просто друзьями?"),
            ("notting-hill-1999", "Книжный магазин, кинозвезда и обычный парень."),
            ("pretty-woman-1990", "Сказка о Золушке на бульваре Голливуда."),
            ("pride-prejudice-2005", "Джейн Остин, туман на рассвете и мистер Дарси."),
            ("le-fabuleux-destin-damelie-poulain-2001", "Париж, маленькие чудеса и робкая любовь."),
            ("eternal-sunshine-of-the-spotless-mind-2004", "Стереть человека из памяти — и влюбиться снова."),
        ],
    },
]


def banner_html(title, meta, href, still, poster, accent, tags=("Топ-10", "Выбор редакции")):
    """Слайд карусели (/films): кадр фильма на весь слайд, плашки сверху, крупное название и строка
    деталей снизу слева. Размеры — от высоты слайда (vh внутри iframe), поэтому любой экран."""
    badges = "".join(f'<span class="tg">{t}</span>' for t in tags)
    return f"""<style>
.s{{--g:max(14px,6vh);position:relative;display:block;height:100vh;overflow:hidden;color:#fff;text-decoration:none;
background:#111;font-family:system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}}
.im{{position:absolute;inset:0;background-image:url({still}),url({poster});background-size:cover;
background-position:center top;transform-origin:50% 0;transform:scale(1.32);transition:transform 6s ease-out}}
.s:hover .im{{transform:scale(1.38)}}
.sh{{position:absolute;inset:0;background:linear-gradient(0deg,#000 0%,rgba(0,0,0,.85) 26%,rgba(0,0,0,.4) 46%,transparent 68%),
linear-gradient(90deg,rgba(0,0,0,.45),transparent 50%)}}
.ft{{position:absolute;left:var(--g);right:var(--g);bottom:var(--g);display:flex;flex-direction:column;
align-items:flex-start;gap:max(5px,2vh)}}
.tags{{display:flex;gap:max(4px,1.2vh)}}
.tg{{padding:max(2px,.7vh) max(6px,1.6vh);border-radius:max(4px,.9vh);background:{accent};
font-size:max(9px,min(3.4vh,11px));font-weight:700;letter-spacing:.08em;text-transform:uppercase}}
.tg+.tg{{background:rgba(255,255,255,.16);backdrop-filter:blur(6px)}}
.h{{margin:0;max-width:100%;font-size:max(17px,min(8vh,32px));line-height:1.1;font-weight:700;letter-spacing:-.01em;text-shadow:0 2px 16px rgba(0,0,0,.5);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}
.m{{max-width:100%;font-size:max(11px,min(3.8vh,14px));color:rgba(255,255,255,.72);white-space:nowrap;
overflow:hidden;text-overflow:ellipsis}}
.m b{{color:#fff;font-weight:600}}
@media (max-height:220px){{.tg+.tg{{display:none}}}}
</style><a class="s" href="{href}" target="_top" aria-label="{title}"><div class="im"></div><div class="sh"></div>
<div class="ft"><div class="tags">{badges}</div><h2 class="h">{title}</h2><div class="m">{meta}</div></div></a>"""


# Баннеры, которые больше не нужны (удаляются при запуске).
OBSOLETE = ["Подборки: выбор редакции", "Карточки фильмов: драмы", "Книги: топ-10 драм", "Выбор редакции: четыре топ-10",
            "Подборки: фильмы о любви", "Сериалы: смех без перерыва"]

FILMS = [{"type": "page", "page": "films"}]

# Слайды карусели на /films: (заголовок, подборка, фильм-кадр, строка деталей, цвет плашек)
SLIDES = [
    ("Фильмы: топ-10 авторского кино", "Авторское кино", "top-10-avtorskoe-kino", "the-grand-budapest-hotel-2014",
     "Линч, Тарантино, Андерсон", "rgba(124,58,237,.85)"),
    ("Фильмы: топ-10 о любви", "Фильмы о любви", "top-10-filmy-o-lyubvi", "la-la-land-2016",
     "мелодрамы 1989–2016", "rgba(225,29,72,.85)"),
    ("Фильмы: топ-10 драм", "Драмы", "top-10-dramy", "the-shawshank-redemption-1994",
     "от «Шоушенка» до «Зелёной мили»", "rgba(2,132,199,.85)"),
    ("Фильмы и сериалы: подростковые комедии", "Подростковые комедии", "top-10-amerikanskie-podrostkovye-komedii",
     "superbad-2007", "США, 1994–2010", "rgba(234,88,12,.85)"),
]


class Api:
    def __init__(self, base):
        self.base = base.rstrip("/") + "/api/v1"
        self.token = None

    def call(self, method, path, body=None, ok=(200, 201, 204)):
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(self.base + path, data=data, method=method)
        req.add_header("content-type", "application/json")
        if self.token:
            req.add_header("authorization", "Bearer " + self.token)
        try:
            with urllib.request.urlopen(req) as r:
                raw = r.read()
                status = r.status
        except urllib.error.HTTPError as e:
            raw, status = e.read(), e.code
        if status not in ok:
            raise SystemExit(f"{method} {path} -> {status}: {raw[:400]!r}")
        return json.loads(raw) if raw else None


def youtube_still(entity):
    """Широкий кадр без полос: maxresdefault первого трейлера, у которого он есть."""
    for t in (entity.get("metadata") or {}).get("trailers") or []:
        if t.get("provider") != "youtube":
            continue
        url = f"https://i.ytimg.com/vi/{t['id']}/maxresdefault.jpg"
        try:
            with urllib.request.urlopen(url, timeout=10) as r:
                if r.status == 200 and len(r.read()) > 30_000:
                    return url
        except urllib.error.URLError:
            pass
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://localhost")
    ap.add_argument("--login", default="admin@nexus.local")
    ap.add_argument("--password", default="", help="пусто — /auth/dev/login")
    a = ap.parse_args()
    api = Api(a.base)
    if a.password:
        tok = api.call("POST", "/auth/login", {"login": a.login, "password": a.password})
    else:  # dev-окружение: DEV_LOGIN=true
        tok = api.call("POST", "/auth/dev/login", {"login": a.login})
    api.token = tok.get("access_token") or tok.get("access")
    if not api.token:
        raise SystemExit(f"нет access_token в ответе: {list(tok)}")

    featured = {c["slug"]: c for c in api.call("GET", "/social/collections/featured")}
    for c in COLLECTIONS:
        col = featured.get(c["slug"])
        if col is None:
            col = api.call("POST", "/social/collections",
                           {"title": c["title"], "description": c["description"], "is_public": True})
            print("создана", c["title"])
        cid = col["id"]
        api.call("PUT", f"/social/admin/collections/{cid}/featured",
                 {"slug": c["slug"], "theme": c["theme"], "accent_color": c["accent_color"]})
        for pos, (slug, note) in enumerate(c["items"]):
            api.call("PUT", f"/social/admin/collections/{cid}/items/{slug}", {"position": pos, "note": note})
        print("  ок:", c["slug"], len(c["items"]), "фильмов")

    existing = {b["title"]: b for b in api.call("GET", "/catalog/admin/banners?limit=100")["items"]}
    for t in OBSOLETE:
        if t in existing:
            api.call("DELETE", f"/catalog/admin/banners/{existing[t]['id']}")
            print("баннер удалён:", t)
    for pos, (btitle, title, cslug, hero, meta, accent) in enumerate(SLIDES):
        e = api.call("GET", f"/catalog/entities/{hero}")
        still = youtube_still(e) or e["cover_url"]
        html = banner_html(title, f"<b>10 фильмов</b> · {meta}",
                           f"/collections/{cslug}", still, e["cover_url"], accent)
        b = {"title": btitle, "targets": FILMS, "priority": 10, "position": pos}
        body = {"kind": "custom", "title": b["title"], "custom_html": html, "link_url": f"/collections/{cslug}", "targets": b["targets"],
                "exclude_paths": b.get("exclude_paths", []), "priority": b["priority"], "position": b.get("position", 0), "is_active": True}
        if b["title"] in existing:
            api.call("PATCH", f"/catalog/admin/banners/{existing[b['title']]['id']}", body)
            print("баннер обновлён:", b["title"])
        else:
            api.call("POST", "/catalog/admin/banners", body)
            print("баннер создан:", b["title"])


if __name__ == "__main__":
    sys.exit(main())
