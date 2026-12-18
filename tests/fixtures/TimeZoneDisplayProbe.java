import java.util.*;

public class TimeZoneDisplayProbe {
    static class Custom extends TimeZone {
        public int getOffset(int era, int year, int month, int day, int dayOfWeek, int millis) {
            return getRawOffset();
        }
        public int getRawOffset() { return -12600000; }
        public void setRawOffset(int value) {}
        public boolean useDaylightTime() { return true; }
        public boolean inDaylightTime(Date date) { return false; }
        public int getDSTSavings() { return 1800000; }
    }

    static final class OverrideName extends Custom {
        public String getDisplayName(boolean daylight, int style, Locale locale) {
            return daylight + "/" + style + "/" + locale.getLanguage();
        }
    }

    static void show(TimeZone zone) {
        System.out.println(zone.getDisplayName());
        System.out.println(zone.getDisplayName(Locale.US));
        System.out.println(zone.getDisplayName(true, TimeZone.SHORT));
        for (int style = 0; style <= 1; style++) {
            System.out.println(zone.getDisplayName(false, style, Locale.FRANCE));
            System.out.println(zone.getDisplayName(true, style, Locale.US));
        }
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.Category.DISPLAY, Locale.JAPAN);
        Locale.setDefault(Locale.Category.FORMAT, Locale.GERMANY);
        for (String id : new String[]{"America/New_York", "Europe/Berlin", "Asia/Tokyo", "UTC", "GMT+05:45"}) {
            show(TimeZone.getTimeZone(id));
        }
        Custom custom = new Custom();
        custom.setID("Custom/Zone");
        show(custom);
        show(new OverrideName());
        try {
            custom.getDisplayName(false, -1, null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            custom.getDisplayName(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        System.out.println(TimeZone.class.getField("SHORT").getInt(null));
        System.out.println(TimeZone.class.getField("LONG").getInt(null));
    }
}
