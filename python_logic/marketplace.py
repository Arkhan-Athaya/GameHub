#!/usr/bin/env python3
"""Fetch public storefront offers; no account credentials or external packages."""
import datetime as dt
import json
import re
import sys
import urllib.parse as up
import urllib.request as ur
from decimal import Decimal, InvalidOperation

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

def offer(key, title, url, price, original, currency, discount, end=0):
    return dict(key=str(key),title=str(title)[:140],url=url,price=str(price)[:40],
                original=str(original)[:40],currency=str(currency)[:8],discount=int(discount),end=int(end))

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
                          amount(item["final_price"]),amount(item["original_price"]),currency,discount))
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
                rows.append(offer(item["id"],item["title"],"https://store.epicgames.com/en-US/p/"+slug,"0",original,currency,100,end))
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
        rows.append(offer(item["id"],item["title"],"https://www.gog.com/en/game/"+slug,final,base,currency,discount))
    return rows

def run():
    result=[]
    for name, loader in [("Steam",steam),("Epic Games",epic),("GOG",gog)]:
        try:
            result.append({"source":name,"ok":True,"offers":loader()[:48]})
        except Exception as exc:
            result.append({"source":name,"ok":False,"offers":[],"error":type(exc).__name__})
    return result

if __name__=="__main__":
    print(json.dumps(run(),ensure_ascii=False))
