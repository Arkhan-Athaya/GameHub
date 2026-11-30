#!/usr/bin/env python3
"""Offline compatibility engine. Input JSON is provided by the Rust web server."""
import json
import re
import sys
from dataclasses import dataclass

def normalize(value):
    return re.sub(r"[^a-z0-9]", "", str(value or "").casefold())

def model(value):
    return normalize(re.sub(r"\b(?:intel|nvidia|amd|geforce|radeon)\b", "", str(value or ""), flags=re.I))

@dataclass(frozen=True)
class Device:
    os: str
    cpu: str
    gpu: str
    ram: int
    storage: int
    directx: int = 0
    ssd: bool = False

    @classmethod
    def from_dict(cls, data):
        return cls(
            str(data.get("os") or ""), str(data.get("cpu") or ""),
            str(data.get("gpu") or ""), int(data.get("ram") or 0),
            int(data.get("storage") or 0), int(data.get("directx") or 0),
            bool(data.get("ssd")),
        )

class Compatibility:
    def __init__(self, device, minimum, recommended):
        self.device = device
        self.minimum = minimum
        self.recommended = recommended

    @staticmethod
    def numeric(actual, needed):
        if not needed or not actual:
            return "unknown"
        return "pass" if actual >= needed else "fail"

    def compare(self, req, minimum=False):
        d = self.device
        def exact(actual, required, high, normalizer):
            a, b = normalizer(actual), normalizer(required)
            if not a or not b:
                return "unknown"
            if a == b or (minimum and a == normalizer(high)):
                return "pass"
            return "unknown"
        dx = re.search(r"\d+", str(req.get("directx") or ""))
        storage = self.numeric(d.storage, req.get("storage", 0))
        if storage == "pass" and "ssd" in str(req.get("storage_label", "")).lower() and not d.ssd:
            storage = "fail"
        return {
            "os": exact(d.os, req.get("os"), self.recommended.get("os"), normalize),
            "cpu": exact(d.cpu, req.get("cpu"), self.recommended.get("cpu"), model),
            "gpu": exact(d.gpu, req.get("gpu"), self.recommended.get("gpu"), model),
            "ram": self.numeric(d.ram, req.get("ram", 0)),
            "storage": storage,
            "directx": self.numeric(d.directx, int(dx.group()) if dx else 0),
        }

    def evaluate(self):
        low = self.compare(self.minimum, True)
        high = self.compare(self.recommended)
        if all(v == "pass" for v in high.values()) and all(v == "pass" for v in low.values()):
            status = "recommended"
        elif all(v == "pass" for v in low.values()):
            status = "minimum"
        elif "fail" in low.values():
            status = "below"
        else:
            status = "unknown"
        return {"status": status, "minimum": low, "recommended": high}

def evaluate(payload):
    return Compatibility(Device.from_dict(payload["device"]), payload["minimum"], payload["recommended"]).evaluate()

def selftest():
    req = {"os":"Windows 10 64-bit","cpu":"Core i7-6700","gpu":"GTX 1060 6 GB","ram":12,"storage":70,"storage_label":"70 GB SSD","directx":"12"}
    high = dict(req, cpu="Core i7-12700", gpu="RTX 2060 Super", ram=16)
    device = dict(high, ssd=True, directx=12)
    assert evaluate({"device":device,"minimum":req,"recommended":high})["status"] == "recommended"
    device.update(ram=8)
    assert evaluate({"device":device,"minimum":req,"recommended":high})["status"] == "below"
    device.update(ram=16,cpu="Unknown CPU")
    assert evaluate({"device":device,"minimum":req,"recommended":high})["status"] == "unknown"
    device.update(cpu=high["cpu"],ssd=False)
    assert evaluate({"device":device,"minimum":req,"recommended":high})["status"] == "below"
    print("4 compatibility tests passed")

if __name__ == "__main__":
    if sys.argv[1:] == ["--selftest"]:
        selftest()
    else:
        print(json.dumps(evaluate(json.loads(sys.argv[1])), ensure_ascii=False))
