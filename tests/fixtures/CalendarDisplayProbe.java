import java.util.*;

public class CalendarDisplayProbe {
    static final int[] styles = {Calendar.SHORT, Calendar.LONG, Calendar.NARROW_FORMAT,
        Calendar.SHORT_STANDALONE, Calendar.LONG_STANDALONE, Calendar.NARROW_STANDALONE};

    static String sorted(Map<String,Integer> names) {
        if (names == null) return "null";
        String[] keys = names.keySet().toArray(new String[0]);
        Arrays.sort(keys);
        StringBuilder out = new StringBuilder();
        for (String key : keys) out.append(key).append('=').append(names.get(key)).append(',');
        return out.toString();
    }

    static void show(Calendar c, Locale locale) {
        for (int field : new int[]{Calendar.ERA, Calendar.YEAR, Calendar.MONTH, Calendar.DAY_OF_WEEK,
                Calendar.AM_PM, Calendar.MINUTE}) {
            System.out.println(field + "/" + sorted(c.getDisplayNames(field, Calendar.ALL_STYLES, locale)));
            for (int style : styles) {
                System.out.println(style + "/" + c.getDisplayName(field, style, locale)
                    + "/" + sorted(c.getDisplayNames(field, style, locale)));
            }
        }
    }

    static void rejects(Runnable call) {
        try {
            call.run();
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("illegal");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    public static void main(String[] args) {
        TimeZone utc = TimeZone.getTimeZone("UTC");
        Calendar c = new GregorianCalendar(utc, Locale.US);
        c.setTimeInMillis(1593604800000L);
        for (Locale locale : new Locale[]{Locale.US, Locale.JAPAN, Locale.FRANCE, new Locale("pl"),
                new Locale("ru"), new Locale("ar"), Locale.ROOT}) show(c, locale);
        for (String type : new String[]{"japanese", "buddhist"}) {
            Calendar other = new Calendar.Builder().setCalendarType(type).setTimeZone(utc)
                .setInstant(1561982400000L).build();
            show(other, Locale.JAPAN);
            show(other, new Locale("th", "TH"));
        }
        c.getDisplayNames(Calendar.MONTH, Calendar.LONG, Locale.US).clear();
        System.out.println(c.getDisplayNames(Calendar.MONTH, Calendar.LONG, Locale.US).size());
        rejects(() -> c.getDisplayName(17, Calendar.SHORT, null));
        rejects(() -> c.getDisplayNames(-1, Calendar.LONG, null));
        rejects(() -> c.getDisplayName(Calendar.MONTH, 0, Locale.US));
        for (int style : new int[]{3, 32771, 32768}) {
            try {
                System.out.println(c.getDisplayName(Calendar.MONTH, style, Locale.US));
            } catch (IllegalArgumentException expected) { System.out.println("illegal"); }
            try {
                System.out.println(sorted(c.getDisplayNames(Calendar.MONTH, style, Locale.US)));
            } catch (IllegalArgumentException expected) { System.out.println("illegal"); }
        }
        rejects(() -> c.getDisplayName(Calendar.YEAR, Calendar.LONG, null));
        rejects(() -> c.getDisplayNames(Calendar.HOUR, Calendar.SHORT, null));
        c.setLenient(false);
        c.set(Calendar.MONTH, 14);
        System.out.println(c.getDisplayName(Calendar.HOUR, Calendar.SHORT, Locale.US));
        System.out.println(c.getDisplayNames(Calendar.MONTH, Calendar.LONG, Locale.US).size());
        rejects(() -> c.getDisplayName(Calendar.MONTH, Calendar.SHORT, Locale.US));
    }
}
