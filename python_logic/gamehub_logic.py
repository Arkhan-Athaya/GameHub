#!/usr/bin/env python3
"""Python Logic GameHub. Membaca MySQL untuk simulasi klaim lokal."""

import argparse
import json
import os
from contextlib import closing
from urllib.parse import unquote, urlsplit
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
            raise ValueError("Harga dan identitas key wajib valid.")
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
        return {"berhasil": True, "key_tersedia": bool(self.__kode_key), "saldo": anggota.saldo_poin}


def read_snapshot(member_id: int | None):
    import pymysql

    url = urlsplit(os.environ.get("DATABASE_URL", "mysql://root:@127.0.0.1:3306/gamehub_db"))
    if url.scheme != "mysql" or not url.hostname or not url.path.strip("/"):
        raise ValueError("DATABASE_URL MySQL tidak valid.")

    with closing(pymysql.connect(
        host=url.hostname,
        port=url.port or 3306,
        user=unquote(url.username or ""),
        password=unquote(url.password or ""),
        database=unquote(url.path.lstrip("/")),
        charset="utf8mb4",
        connect_timeout=4,
        read_timeout=4,
    )) as connection, connection.cursor() as cursor:
        cursor.execute(
            "SELECT handle, points, password_hash IS NULL FROM users "
            "WHERE role='member' AND (%s IS NULL OR id=%s) ORDER BY id LIMIT 1",
            (member_id, member_id),
        )
        account = cursor.fetchone()
        if member_id is not None and account is None:
            raise ValueError("Akun Member tidak tersedia.")
        name, balance, demo = account or ("Member", 0, False)
        cursor.execute("SELECT title,points FROM surveys WHERE active ORDER BY id LIMIT 1")
        survey = cursor.fetchone()
        cursor.execute(
            "SELECT r.title,r.cost,k.id FROM rewards r JOIN key_inventory k ON k.reward_id=r.id "
            "WHERE k.status='AVAILABLE' AND k.demo=%s ORDER BY r.id,k.id LIMIT 1",
            (demo,),
        )
        reward = cursor.fetchone()
        return name, balance, survey, reward


def simulate(member_id: int | None) -> dict:
    name, starting_balance, survey, reward = read_snapshot(member_id)
    member = Anggota(name, starting_balance)
    contents: list[KontenGameHub] = []
    if survey:
        contents.append(SurveiSponsor(*survey))
    if reward:
        title, price, key_id = reward
        contents.append(HadiahKey(title, price, str(key_id)))
    result = [{**item.info_konten(), **item.proses_klaim(member)} for item in contents]
    earned = survey[1] if survey else 0
    cost = reward[1] if reward else 0
    return {
        "mode": "simulasi",
        "saldo_awal": starting_balance,
        "saldo_akhir": member.saldo_poin,
        "konten": result,
        "operator": {
            "tambah": starting_balance + earned,
            "kurang": member.saldo_poin - starting_balance,
            "kali": 2 * earned,
            "bagi": cost / earned if earned else None,
            "modulo": starting_balance % earned if earned else None,
            "perbandingan": starting_balance >= cost,
            "logika": bool(reward) and (starting_balance >= cost or starting_balance + earned >= cost),
        },
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Python Logic GameHub")
    parser.add_argument("--json", action="store_true", help="Keluarkan satu dokumen JSON.")
    parser.add_argument("--member-id", type=int, help="ID Member yang digunakan pada simulasi.")
    args = parser.parse_args()
    try:
        hasil = simulate(args.member_id)
    except ImportError:
        parser.exit(1, "Pasang PyMySQL dengan python -m pip install -r python_logic/requirements.txt.\n")
    except (ValueError, OSError) as error:
        parser.exit(1, f"{error}\n")
    if args.json:
        print(json.dumps(hasil, ensure_ascii=False))
        return
    print(f"Simulasi GameHub | {hasil['saldo_awal']} → {hasil['saldo_akhir']} PTS")
    for item in hasil["konten"]:
        status = "berhasil" if item["berhasil"] else "gagal"
        print(f"{item['judul']}: {status}")


if __name__ == "__main__":
    main()
