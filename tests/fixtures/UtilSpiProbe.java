import java.io.PrintWriter;
import java.util.*;
import java.util.spi.*;

public class UtilSpiProbe implements ToolProvider {
    public String name() { return "javawc-util-spi-probe"; }
    public int run(PrintWriter out, PrintWriter err, String... args) {
        out.print("out:" + args.length);
        err.print("err:" + args[0]);
        if (args.length == 1) throw new IllegalStateException();
        return 42;
    }
    static final class CurrencyNames extends CurrencyNameProvider {
        public Locale[] getAvailableLocales() { return new Locale[]{Locale.US}; }
        public String getSymbol(String currency, Locale locale) { return currency; }
    }
    static final class LocaleNames extends LocaleNameProvider {
        public Locale[] getAvailableLocales() { return new Locale[]{Locale.US}; }
        public String getDisplayLanguage(String s, Locale l) { return s; }
        public String getDisplayCountry(String s, Locale l) { return s; }
        public String getDisplayVariant(String s, Locale l) { return s; }
    }
    static final class Data extends CalendarDataProvider {
        public Locale[] getAvailableLocales() { return new Locale[]{Locale.US}; }
        public int getFirstDayOfWeek(Locale l) { return 1; }
        public int getMinimalDaysInFirstWeek(Locale l) { return 2; }
    }
    static final class Zone extends TimeZoneNameProvider {
        public Locale[] getAvailableLocales() { return new Locale[]{Locale.US}; }
        public String getDisplayName(String id, boolean dst, int style, Locale l) { return id; }
    }
    static final class CalendarNames extends CalendarNameProvider {
        public Locale[] getAvailableLocales() { return new Locale[]{Locale.US}; }
        public String getDisplayName(String type,int field,int v,int style,Locale l) { return type; }
        public Map<String,Integer> getDisplayNames(String type,int field,int style,Locale l) { return Collections.emptyMap(); }
    }
    public static void main(String[] args) {
        CurrencyNameProvider p = new CurrencyNames();
        for (Locale locale : new Locale[]{Locale.US, Locale.ENGLISH, Locale.ROOT, Locale.JAPAN}) {
            for (String currency : new String[]{"USD","usd","€","GB",null}) {
                try { System.out.println(p.getDisplayName(currency, locale)); }
                catch (RuntimeException e) { System.out.println(e); }
            }
        }
        LocaleNameProvider names = new LocaleNames();
        System.out.println(names.getDisplayScript(null, null));
        System.out.println(names.getDisplayUnicodeExtensionKey("ca", Locale.US));
        try { names.getDisplayUnicodeExtensionType("japanese",null,Locale.US); }
        catch (NullPointerException ok) { System.out.println("null rejected"); }
        CalendarDataProvider data = new Data();
        System.out.println(data.getFirstDayOfWeek(Locale.US) + data.getMinimalDaysInFirstWeek(Locale.US));
        CalendarNameProvider cal = new CalendarNames();
        System.out.println(cal.isSupportedLocale(Locale.US));
        TimeZoneNameProvider zone = new Zone();
        System.out.println(zone.getGenericDisplayName("UTC", 0, Locale.US));
        System.out.println(ToolProvider.findFirst("javawc-util-missing").isPresent());
        ToolProvider tool = ToolProvider.findFirst("javawc-util-spi-probe").get();
        System.out.println(tool.description().isPresent());
        System.out.println(tool.run(System.out,System.out,"x","y"));
        try { tool.run(System.out,System.out,"z"); }
        catch (IllegalStateException expected) { System.out.println("failure"); }
        try { tool.run(System.out,System.out,"z",null); }
        catch (NullPointerException expected) { System.out.println("null arg"); }
    }
}
