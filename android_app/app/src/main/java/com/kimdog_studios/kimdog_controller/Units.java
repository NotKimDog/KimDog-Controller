package com.kimdog_studios.kimdog_controller;

import android.content.SharedPreferences;

import org.json.JSONObject;

import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The units readings are shown in: the PC's, or this device's own. Everything arrives in metric. */
final class Units {
    final boolean fromPc;
    final String distance, temperature, pressure, weight, power, torque, fuel;

    private static final Pattern NAMED = Pattern.compile("^(.*) \\(([^()]*)\\)$");

    private Units(boolean fromPc, JSONObject pc, SharedPreferences own) {
        this.fromPc = fromPc;
        String country = Locale.getDefault().getCountry();
        boolean us = country.equals("US"), gb = country.equals("GB");
        String speed = own.getString("units", "");
        distance = pick(pc, own, "distance", speed.equals("imperial") ? "mi" : speed.equals("metric") ? "km" : us || gb ? "mi" : "km");
        temperature = pick(pc, own, "temperature", us ? "F" : "C");
        pressure = pick(pc, own, "pressure", us || gb ? "psi" : "bar");
        weight = pick(pc, own, "weight", us ? "lb" : "kg");
        power = pick(pc, own, "power", us || gb ? "bhp" : "kW");
        torque = pick(pc, own, "torque", us ? "lbft" : "Nm");
        fuel = pick(pc, own, "fuel", us ? "usgal" : "L");
    }

    private static String pick(JSONObject pc, SharedPreferences own, String key, String otherwise) {
        if (pc != null && pc.has(key)) return pc.optString(key);
        // Speed has its own older setting, already part of what it falls back on.
        return key.equals("distance") ? otherwise : own.getString("unit_" + key, otherwise);
    }

    static Units from(SharedPreferences preferences) {
        JSONObject pc = null;
        if (preferences.getBoolean("match_units", true)) {
            try { pc = new JSONObject(preferences.getString("pc_look", "")).optJSONObject("units"); }
            catch (Exception notHeardYet) { /* This device's own, until the PC answers. */ }
        }
        if (pc != null && pc.length() == 0) pc = null;
        return new Units(pc != null, pc, preferences);
    }

    String speed() { return distance.equals("mi") ? "mph" : "km/h"; }

    String degrees(double celsius) {
        return Math.round(temperature.equals("F") ? celsius * 1.8 + 32 : celsius) + " °" + temperature;
    }

    /** A reading as it should be shown. */
    static final class Reading {
        final String name, unit;
        final double value;

        Reading(String name, double value, String unit) {
            this.name = name;
            this.value = value;
            this.unit = unit;
        }
    }

    /** Some games name the unit in the label only, as "Engine power (W)". */
    Reading show(String label, double value, String unit) {
        String name = label, from = unit;
        if (from.isEmpty()) {
            Matcher named = NAMED.matcher(label);
            if (named.matches()) {
                Reading known = convert(named.group(1), value, named.group(2));
                if (known != null) return known;
            }
        }
        Reading known = convert(name, value, from);
        return known != null ? known : new Reading(label, value, unit);
    }

    private Reading convert(String name, double value, String unit) {
        switch (unit) {
            case "km/h": return new Reading(name, distance.equals("mi") ? value / 1.609344 : value, speed());
            case "km": return distance.equals("mi") ? new Reading(name, value / 1.609344, "mi") : new Reading(name, value, "km");
            case "°C": return new Reading(name, temperature.equals("F") ? value * 1.8 + 32 : value, "°" + temperature);
            case "kg":
                if (weight.equals("lb")) return new Reading(name, value * 2.2046226, "lb");
                if (weight.equals("t") && value >= 1000) return new Reading(name, value / 1000, "t");
                return new Reading(name, value, "kg");
            case "psi": return pressureOf(name, value);
            case "bar": return pressureOf(name, value * 14.503774);
            case "kPa": return pressureOf(name, value * 0.14503774);
            case "W": return powerOf(name, value);
            case "kW": return powerOf(name, value * 1000);
            case "bhp": case "hp": return powerOf(name, value * 745.69987);
            case "N·m": case "Nm": case "N*m":
                return torque.equals("lbft") ? new Reading(name, value * 0.73756215, "lb·ft") : new Reading(name, value, "N·m");
            case "L": case "l":
                if (fuel.equals("gal")) return new Reading(name, value / 4.54609, "gal");
                if (fuel.equals("usgal")) return new Reading(name, value / 3.785411784, "US gal");
                return new Reading(name, value, "L");
            default: return null;
        }
    }

    private Reading pressureOf(String name, double psi) {
        return pressure.equals("bar") ? new Reading(name, psi / 14.503774, "bar") : new Reading(name, psi, "psi");
    }

    private Reading powerOf(String name, double watts) {
        double per = power.equals("kW") ? 1000 : power.equals("PS") ? 735.49875 : 745.69987;
        return new Reading(name, watts / per, power);
    }
}
