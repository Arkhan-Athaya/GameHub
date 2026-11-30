#!/usr/bin/env python3
"""Fetch public storefront offers; no account credentials or external packages."""
import datetime as dt
import json
import re
import sys
import urllib.parse as up
import urllib.request as ur
from decimal import Decimal, InvalidOperation, ROUND_HALF_UP
from urllib.parse import urlsplit

def fetch(base, params):
    url = base + "?" + up.urlencode(params)
    req = ur.Request(url, headers={"Accept":"application/json","User-Agent":"GameHub/1.0"})
    with ur.urlopen(req, timeout=10) as response:
        raw = response.read(4_000_001)
    if len(raw) > 4_000_000:
        raise ValueError("Response too large")
    return json.loads(raw)

def timestamp(value):
    return int(dt.datetime.fromisoformat(value.replace("Z","+00:00")).timestamp())

def cover_url(value):
    if not isinstance(value,str):
        return ""
    if value.startswith("//"):
        value="https:"+value
    p=urlsplit(value)
    allowed={"cdn.akamai.steamstatic.com","cdn.cloudflare.steamstatic.com","shared.akamai.steamstatic.com","shared.fastly.steamstatic.com","shared.cloudflare.steamstatic.com","cdn.fastly.steamstatic.com","store.akamai.steamstatic.com","store.fastly.steamstatic.com","store.cloudflare.steamstatic.com","images.gog-statics.com","cdn1.epicgames.com","cdn2.unrealengine.com","cdn1.unrealengine.com"}
    return value if p.scheme=="https" and p.netloc in allowed and len(value)<=1024 else ""

def offer(key, title, url, price, original, currency, discount, end=0, cover=""):
    return dict(key=str(key),title=str(title)[:140],url=url,price=str(price)[:40],
                original=str(original)[:40],currency=str(currency).upper()[:8],discount=int(discount),end=int(end),cover=cover_url(cover))

def steam():
    data=fetch("https://store.steampowered.com/api/featuredcategories",{"cc":"id","l":"english"})
    rows=[]
    for item in data["specials"]["items"]:
        if item.get("type") != 0 or not item.get("discounted") or not item.get("id"):
            continue
        discount=int(item["discount_percent"])
        if not 0 < discount <= 100: continue
        currency=item.get("currency","")
        if not currency or item.get("final_price") is None or item.get("original_price") is None: continue
        def amount(value):
            return format(Decimal(value)/100,"f")
        # Steam storefront returns prices in hundredths, including IDR.
        rows.append(offer(item["id"],item["name"],"https://store.steampowered.com/app/"+str(int(item["id"])),
                          amount(item["final_price"]),amount(item["original_price"]),currency,discount,cover=item.get("large_capsule_image") or item.get("small_capsule_image") or ("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/"+str(int(item["id"]))+"/header.jpg")))
    return rows

def epic():
    data=fetch("https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions",{"locale":"en-US","country":"ID","allowCountries":"ID"})
    rows=[]; now=int(dt.datetime.now(dt.timezone.utc).timestamp())
    for item in data["data"]["Catalog"]["searchStore"]["elements"]:
        price=item.get("price",{}).get("totalPrice",{})
        if price.get("discountPrice")!=0 or not price.get("originalPrice",0): continue
        for group in (item.get("promotions") or {}).get("promotionalOffers") or []:
            for promo in group.get("promotionalOffers",[]):
                if promo.get("discountSetting",{}).get("discountPercentage")!=0: continue
                start,end=timestamp(promo["startDate"]),timestamp(promo["endDate"])
                if not start<=now<end: continue
                mappings=item.get("offerMappings") or item.get("catalogNs",{}).get("mappings") or []
                slug=next((m.get("pageSlug") for m in mappings if m.get("pageSlug")),None) or item.get("productSlug")
                if not slug or not re.fullmatch(r"[a-zA-Z0-9_-]+",slug): continue
                currency=price.get("currencyCode","")
                if not currency: continue
                original=price.get("fmtPrice",{}).get("originalPrice","")
                images=item.get("keyImages") or []
                cover=next((im.get("url") for im in images if im.get("type") in ("OfferImageWide","DieselStoreFrontWide","Thumbnail") and im.get("url")),"")
                rows.append(offer(item["id"],item["title"],"https://store.epicgames.com/en-US/p/"+slug,"0",original,currency,100,end,cover))
    return rows

def gog():
    data=fetch("https://catalog.gog.com/v1/catalog",{"limit":48,"order":"desc:discountPercentage","discounted":"eq:true","productType":"in:game","countryCode":"ID","locale":"en-US","currencyCode":"USD"})
    rows=[]
    for item in data["products"]:
        price=item.get("price") or {}
        raw=price.get("discount",price.get("discountPercentage",0))
        if isinstance(raw,dict): raw=raw.get("percentage",0)
        try: discount=int(str(raw).strip("-% "))
        except (ValueError,TypeError): continue
        if not 0<discount<=100: continue
        slug=item.get("slug","")
        if not re.fullmatch(r"[a-zA-Z0-9_-]+",slug): continue
        final=price.get("final"); base=price.get("base")
        if final is None or base is None: continue
        # GOG catalog often returns formatted currency strings; preserve them.
        currency=price.get("currency") or "USD"
        if isinstance(currency,dict): currency=currency.get("code","USD")
        cover=item.get("coverHorizontal") or item.get("image") or item.get("coverVertical") or ""
        if isinstance(cover,dict): cover=cover.get("url","")
        rows.append(offer(item["id"],item["title"],"https://www.gog.com/en/game/"+slug,final,base,currency,discount,cover=cover))
    return rows

def amount_decimal(raw, currency):
    # Reject ambiguous formatted amounts instead of silently changing their scale.
    text=str(raw).strip()
    text=re.sub(r"(?i)^(?:US\$|USD|IDR|Rp|EUR|GBP|\$|€|£)\s*","",text)
    text=re.sub(r"(?i)\s*(?:USD|IDR|EUR|GBP)$","",text).strip()
    if currency=="IDR" and re.fullmatch(r"\d{1,3}(?:\.\d{3})+(?:,\d{2})?",text):
        text=text.replace(".","").replace(",",".")
    elif re.fullmatch(r"\d{1,3}(?:,\d{3})+(?:\.\d{1,2})?",text):
        text=text.replace(",","")
    elif re.fullmatch(r"\d+,\d{1,2}",text):
        text=text.replace(",",".")
    if not re.fullmatch(r"\d+(?:\.\d{1,4})?",text):
        return None
    value=Decimal(text)
    return value if value.is_finite() and value>=0 else None

def fx_rates():
    try:
        data=fetch("https://api.frankfurter.dev/v1/latest",{"base":"USD"})
        base={k:Decimal(str(v)) for k,v in data["rates"].items() if Decimal(str(v))>0}
        base["USD"]=Decimal(1)
        idr=base["IDR"]
        return {k:v/idr for k,v in base.items()},str(data["date"])
    except Exception:
        return {},""

def convert(raw,currency,rates):
    amount=amount_decimal(raw,currency)
    if amount is None: return None
    if amount==0: return 0
    if currency!="IDR":
        rate=rates.get(currency)
        if not rate: return None
        amount=amount/rate
    value=int(amount.quantize(Decimal("1"),rounding=ROUND_HALF_UP))
    return value if 0<=value<=1_000_000_000_000 else None

def run():
    result=[]
    for name, loader in [("Steam",steam),("Epic Games",epic),("GOG",gog)]:
        try:
            result.append({"source":name,"ok":True,"offers":loader()[:48]})
        except Exception as exc:
            result.append({"source":name,"ok":False,"offers":[],"error":type(exc).__name__})
    rates,date=fx_rates() if any(b["ok"] and any(o["currency"]!="IDR" for o in b["offers"]) for b in result) else ({},"")
    for batch in result:
        for o in batch["offers"]:
            o["idr"]=convert(o["price"],o["currency"],rates)
            o["original_idr"]=convert(o["original"],o["currency"],rates)
            o["rate_date"]=date if o["currency"]!="IDR" and o["idr"] is not None else ""
    return result

def selftest():
    assert convert("249500.00","IDR",{})==249500
    assert convert("Rp 249.500","IDR",{})==249500
    assert convert("$9.99","USD",{"USD":Decimal("0.0000625")})==159840
    assert convert("0","USD",{})==0
    assert convert("$9.99","USD",{}) is None
    assert convert("invalid","IDR",{}) is None
    print("6 currency tests passed")

if __name__=="__main__":
    if sys.argv[1:]==["--selftest"]:
        selftest()
    else:
        print(json.dumps(run(),ensure_ascii=False))
