import java.io.StringReader;
import java.util.*;

public class UtilDescriptionsProbe {
    static void calendar(Calendar c) {
        c.setTimeInMillis(0);
        System.out.println(c.toString());
        c.set(Calendar.YEAR, 2020);
        System.out.println(c);
        c.clear();
        System.out.println(c);
        c.set(2024, Calendar.FEBRUARY, 29, 10, 3, 5);
        System.out.println(c);
        System.out.println(c.isSet(Calendar.DAY_OF_WEEK));
        c.getTimeInMillis();
        System.out.println(c);
        c.get(Calendar.YEAR);
        System.out.println(c);
        c.setLenient(false);
        c.set(Calendar.MONTH, 14);
        System.out.println(c);
    }

    static void scanner(Scanner s) {
        s.useLocale(Locale.US);
        System.out.println(s.toString());
        System.out.println(s.hasNext());
        System.out.println(s);
        System.out.println(s.nextInt());
        System.out.println(s);
        System.out.println(s.hasNext());
        System.out.println(s);
        System.out.println(s.next());
        System.out.println(s);
        s.close();
        System.out.println(s);
    }

    public static void main(String[] args) {
        calendar(new GregorianCalendar(TimeZone.getTimeZone("UTC"), Locale.US));
        calendar(Calendar.getInstance(TimeZone.getTimeZone("Asia/Tokyo"), Locale.JAPAN));
        TimeZone zone = TimeZone.getTimeZone("America/New_York");
        System.out.println(zone);
        zone.setID("custom");
        zone.setRawOffset(3600000);
        System.out.println(zone);
        System.out.println(TimeZone.getTimeZone("GMT+05:30"));
        calendar(new GregorianCalendar(new SimpleTimeZone(3600000, "one"), Locale.FRANCE));
        scanner(new Scanner("  12 abc"));
        scanner(new Scanner(new StringReader("  12 abc")));
        for (String text : new String[]{"abc", "abc\n", "abc\nxyz", ""}) {
            Scanner line = new Scanner(text);
            line.findInLine("a");
            System.out.println(line);
            Scanner bounded = new Scanner(text);
            bounded.findWithinHorizon("q", 1);
            System.out.println(bounded);
            bounded.findWithinHorizon("q", 0);
            System.out.println(bounded);
            Scanner greedy = new Scanner(text);
            greedy.findWithinHorizon(".*", 0);
            System.out.println(greedy);
        }
        Scanner s = new Scanner("abc,def").useDelimiter(",");
        for (Locale locale : new Locale[]{Locale.JAPAN, Locale.FRANCE, new Locale("ar"),
            Locale.forLanguageTag("de-DE-u-nu-arab"), Locale.ROOT}) {
            System.out.println(s.useLocale(locale));
        }
        System.out.println(s.next());
        System.out.println(s);
        System.out.println(s.nextLine());
        System.out.println(s);
        System.out.println(s.hasNext());
        System.out.println(s);
    }
}
