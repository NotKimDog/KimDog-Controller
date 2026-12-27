package com.kimdog_studios.kimdog_controller;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.ByteArrayOutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.file.Files;
import java.util.regex.Pattern;

/** Cover and device pictures, kept on this device once fetched so later starts need no download. */
final class Pictures {
    private static final String DEVICES = "https://cdn.kimdog-logistics.com/KimDog_Controller/artwork/devices/";

    /** As the desktop names them: what Windows calls a device, matched to the maker's file. */
    private static final String[][] LOGITECH = {{"g29\\b", "g29"}, {"g920\\b", "g920"}, {"g923.*xbox", "g923-xbox"},
            {"g923.*(playstation|ps)", "g923-ps4"}, {"g923", "g923-pc"}, {"rs50", "rs50-base"}, {"pro racing pedals", "pro-racing-pedals"},
            {"rs pedals", "rs-pedals"}, {"pro.*wheel", "pro-wheel-base"}, {"shifter.*handbrake", "rs-shifter-handbrake"}, {"shifter", "rs-h-shifter"}};
    private static final String[][] THRUSTMASTER = {{"base pedals", "base-pedals"}, {"t-?lcm", "t-lcm-pedals"}, {"th8s", "th8s-shifter"},
            {"th8", "th8a-shifter"}, {"t3pa", "t3pa-pedals"}, {"raceline", "raceline-pedals"}, {"tss", "tss-handbrake"}, {"t-?gt", "t-gt"},
            {"ts-?xw", "ts-xw"}, {"ts-?pc", "ts-pc"}, {"t128.*(x\\b|xbox)", "t128-xbox"}, {"t128", "t128"}, {"t150", "t150"},
            {"t248.*(x\\b|xbox)", "t248-xbox"}, {"t248", "t248"}, {"t300", "t300"}, {"t500", "t500"}, {"t598", "t598"}, {"t818", "t818"},
            {"tmx", "tmx"}, {"\\btx\\b", "tx"}};

    /** Where the maker's picture of a device is kept, or empty if there is none to ask for. */
    static String ofDevice(String name) {
        if (name.startsWith("MOZA ")) return DEVICES + "Moza/" + slug(name.substring(5)).replaceAll("s$", "") + ".png";
        if (name.startsWith("Logitech ")) {
            String found = match(LOGITECH, name);
            return found != null ? DEVICES + "Logitech/" + found + ".webp" : DEVICES + "Logitech/" + slug(name.substring(9)) + ".png";
        }
        if (name.startsWith("Thrustmaster ")) {
            String found = match(THRUSTMASTER, name);
            return found == null ? "" : DEVICES + "Thrustmaster/" + found + ".png";
        }
        return "";
    }

    private static String match(String[][] table, String name) {
        for (String[] one : table) if (Pattern.compile(one[0], Pattern.CASE_INSENSITIVE).matcher(name).find()) return one[1];
        return null;
    }

    private static String slug(String value) {
        return value.toLowerCase(java.util.Locale.ROOT).replaceAll("[^a-z0-9]+", "-").replaceAll("^-|-$", "");
    }

    static byte[] download(String url) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setConnectTimeout(4000);
        connection.setReadTimeout(8000);
        try (InputStream input = connection.getInputStream(); ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[4096];
            int count;
            while ((count = input.read(buffer)) >= 0) output.write(buffer, 0, count);
            return output.toByteArray();
        } finally {
            connection.disconnect();
        }
    }

    /** From this device if it is here already, and from the web the first time. Off the main thread. */
    static Bitmap load(Context context, String url, int wide) throws Exception {
        File folder = new File(context.getCacheDir(), "pictures");
        File kept = new File(folder, Integer.toHexString(url.hashCode()) + "-" + url.length());
        byte[] bytes = kept.isFile() ? Files.readAllBytes(kept.toPath()) : null;
        if (bytes == null) {
            bytes = download(url);
            // Written aside and moved, so a picture cut off half way is never taken as whole.
            if (folder.isDirectory() || folder.mkdirs()) {
                File part = new File(folder, kept.getName() + "." + Thread.currentThread().getId());
                try (FileOutputStream out = new FileOutputStream(part)) { out.write(bytes); }
                if (!part.renameTo(kept)) part.delete();
            }
        }
        return small(bytes, wide);
    }

    /** Decoded no bigger than about twice what is shown. */
    static Bitmap small(byte[] bytes, int wide) {
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        options.inSampleSize = 1;
        while (options.outWidth / (options.inSampleSize * 2) >= wide) options.inSampleSize *= 2;
        options.inJustDecodeBounds = false;
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
    }
}
