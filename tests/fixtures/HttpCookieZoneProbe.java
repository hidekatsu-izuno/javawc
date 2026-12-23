import java.net.HttpCookie;
import java.util.Locale;
import java.util.TimeZone;

public class HttpCookieZoneProbe {
    private static void check(String id, String label) {
        TimeZone.setDefault(TimeZone.getTimeZone(id));
        System.out.print(id + " " + label);
        for (String month : new String[] {"Jan", "Jul"}) {
            long utc = 2209033845L + (month.equals("Jul") ? 182L * 86400 : 0);
            String header = "name=value; Expires=Sun " + month + " 01 2040 12:30:45 GMT" + label;
            long now = System.currentTimeMillis() / 1000;
            long age = HttpCookie.parse(header).get(0).getMaxAge();
            // Cookie age truncates to whole seconds. Compare offsets in minutes.
            System.out.print(" " + (age == 0 ? "expired" : Long.toString(Math.round((utc - age - now) / 60.0))));
        }
        System.out.println();
    }

    public static void main(String[] args) {
        TimeZone original = TimeZone.getDefault();
        Locale language = Locale.getDefault();
        try {
            Locale.setDefault(Locale.JAPAN);
            check("UTC", "CST");
            check("Asia/Shanghai", "CST");
            check("America/Chicago", "CST");
            check("America/Chicago", "CDT");
            check("Asia/Shanghai", "cSt");
            check("Asia/Kolkata", "IST");
            check("Asia/Jerusalem", "IST");
            check("Europe/Dublin", "IST");
            check("Asia/Shanghai", "China Standard Time");
            check("America/Havana", "CST");
            check("Asia/Kolkata", "GMT+02:30");
            check("America/Chicago", "Japan Standard Time");
            check("UTC", "CST");
        } finally {
            Locale.setDefault(language);
            TimeZone.setDefault(original);
        }
    }
}
