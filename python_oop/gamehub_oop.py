#!/usr/bin/env python3
"""Contoh OOP terisolasi. SQLite tetap memegang saldo dan key aplikasi."""

import argparse
import json
from abc import ABC, abstractmethod


class KontenGameHub(ABC):
    def __init__(self, judul: str):
        self.judul = judul

    @abstractmethod
    def info_konten(self) -> dict:
        """Berikan metadata sesuai jenis konten."""

    @abstractmethod
    def proses_klaim(self, anggota: "Anggota") -> dict:
        """Jalankan simulasi klaim sesuai jenis konten."""


class Anggota:
    def __init__(self, nama: str, saldo_poin: int):
        if saldo_poin < 0:
            raise ValueError("Saldo awal tidak boleh negatif.")
        self.nama = nama
        self.__saldo_poin = saldo_poin
        self.__klaim: set[KontenGameHub] = set()

    @property
    def saldo_poin(self) -> int:
        return self.__saldo_poin

    def bisa_klaim(self, konten: KontenGameHub) -> bool:
        return konten not in self.__klaim

    def catat_klaim(self, konten: KontenGameHub, perubahan: int) -> None:
        if not self.bisa_klaim(konten) or self.__saldo_poin + perubahan < 0:
            raise ValueError("Klaim tidak valid.")
        self.__saldo_poin += perubahan
        self.__klaim.add(konten)


class SurveiSponsor(KontenGameHub):
    def __init__(self, judul: str, poin: int):
        super().__init__(judul)
        if poin <= 0:
            raise ValueError("Poin survei harus positif.")
        self.poin = poin

    def info_konten(self) -> dict:
        return {"jenis": "survei", "judul": self.judul, "poin": self.poin}

    def proses_klaim(self, anggota: Anggota) -> dict:
        if not anggota.bisa_klaim(self):
            return {"berhasil": False, "alasan": "sudah_dijawab"}
        anggota.catat_klaim(self, self.poin)
        return {"berhasil": True, "saldo": anggota.saldo_poin}


class HadiahKey(KontenGameHub):
    def __init__(self, judul: str, harga: int, kode_key: str):
        super().__init__(judul)
        if harga <= 0 or not kode_key:
            raise ValueError("Harga dan kode demo wajib valid.")
        self.harga = harga
        self.__kode_key = kode_key
        self.__pemilik: Anggota | None = None

    def info_konten(self) -> dict:
        return {"jenis": "key", "judul": self.judul, "harga": self.harga}

    def proses_klaim(self, anggota: Anggota) -> dict:
        punya_stok = self.__pemilik is None
        cukup_poin = anggota.saldo_poin >= self.harga
        if not (punya_stok and cukup_poin and anggota.bisa_klaim(self)):
            return {"berhasil": False, "alasan": "stok_atau_poin_tidak_memadai"}
        anggota.catat_klaim(self, -self.harga)
        self.__pemilik = anggota
        return {"berhasil": True, "kode": self.__kode_key, "saldo": anggota.saldo_poin}


def demo(saldo: int) -> dict:
    anggota = Anggota("Rizky", saldo)
    konten: list[KontenGameHub] = [
        SurveiSponsor("Survei Peripheral Gaming", 150),
        HadiahKey("Cyberpunk 2077 DLC", 450, "SIMULASI-CP77-0001"),
    ]
    hasil = [{**item.info_konten(), **item.proses_klaim(anggota)} for item in konten]
    return {
        "mode": "simulasi",
        "saldo_awal": saldo,
        "saldo_akhir": anggota.saldo_poin,
        "konten": hasil,
        "operator": {
            "tambah": saldo + 150,
            "kurang": anggota.saldo_poin - saldo,
            "kali": 2 * 150,
            "bagi": 450 / 150,
            "modulo": saldo % 150,
            "perbandingan": saldo >= 450,
            "logika": (saldo >= 450 or saldo + 150 >= 450) and not saldo < 0,
        },
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Simulasi OOP GameHub")
    parser.add_argument("--json", action="store_true", help="Keluarkan satu dokumen JSON.")
    parser.add_argument("--saldo", type=int, default=1250, help="Saldo awal simulasi.")
    args = parser.parse_args()
    if args.saldo < 0:
        parser.error("--saldo harus nol atau lebih.")
    hasil = demo(args.saldo)
    if args.json:
        print(json.dumps(hasil, ensure_ascii=False))
        return
    print(f"Simulasi GameHub | {hasil['saldo_awal']} → {hasil['saldo_akhir']} PTS")
    for item in hasil["konten"]:
        status = "berhasil" if item["berhasil"] else "gagal"
        print(f"{item['judul']}: {status}")


if __name__ == "__main__":
    main()
