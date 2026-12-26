import java.net.HttpCookie;
import java.util.List;

public class HttpCookieParseProbe {
    public static void main(String[] args) {
        parse("double empty", "a=\"\"; Comment=\"\"; Path=\"\"");
        parse("single empty", "a=''; CommentURL=''; Port=''");
        parse("surrounded", " a = \" a=b \"; PATH= '/my path'; Domain=ExAMPLE.COM ");
        parse("mismatched", "a=\"value'; Comment='then\"");
        parse("quoted comma", "sEt-CoOkIe2: first=\"one,two\"; Port=\"80,443\", next=two");
        parse("single quoted comma", "Set-Cookie2: first='one,two', next=three");
        parse("quoted semicolon", "first=\"one;two\"; Comment=\"text; more\"");
        parse("quote count", "Set-Cookie2: first=\"one\\\", next=two");
        parse("odd quote", "Set-Cookie2: first=\"one, next=two");
        parse("invalid name", "$bad=one");
        parse("invalid pair", "good");
        parse("empty header", "Set-Cookie:;;");
        parse("empty trailing cookie", "Set-Cookie2: good=one,");
        // JDK-8380549 also covers Expires without a value.
        parse("attributes absent", "x=y; Path; Domain; Comment; CommentURL;"
                + (Boolean.getBoolean("unjw.reference") ? "" : " Expires;") + " Version;");
        parse("unrecognized and flags", "x=y; SameSite=Strict; Secure=false; HttpOnly=0; Discard=no; Port");
        parse("duplicate attributes", "x=y; Path; Path=/first; Path=/second; Comment=; Comment=ignored;"
                + " Domain=ONE.TEST; Domain=two.test; Port; Port=443");
        parse("max age signs", "Set-Cookie2: a=x; Max-Age=+001, b=x; Max-Age=-2, c=x; Max-Age=-0");
        parse("maximum age", "x=y; Max-Age=9223372036854775807");
        parse("minimum age", "x=y; Max-Age=-9223372036854775808");
        parse("max age overflow", "x=y; Max-Age=9223372036854775808");
        parse("min age overflow", "x=y; Max-Age=-9223372036854775809");
        parse("max age Unicode", "x=y; Max-Age=+\u0661\u06f2\uff13");
        parse("max age supplementary digits", "x=y; Max-Age=\ud835\udfd9");
        parse("max age missing", "x=y; Max-Age");
        parse("max age quoted whitespace", "x=y; Max-Age=\" 42 \"");
        parse("duplicate invalid age", "x=y; Max-Age=10; Max-Age=invalid");
        parse("unspecified age replaced", "x=y; Max-Age=-1; Max-Age=12");
        parse("version zero", "x=y; Version=0");
        parse("version invalid Unicode", "x=y; Version=\uff12");
        parse("version overflow ignored", "x=y; Version=2147483648");
        parse("version invalid before expires", "x=y; Version=2; Expires=not-a-date");
        parse("expires and first age", "x=y; Max-Age=77; Expires=not-a-date");
        // JDK-8351983. Max-Age wins regardless of attribute order.
        parse("expires and later age", Boolean.getBoolean("unjw.reference")
                ? "x=y; Max-Age=77; Expires=not-a-date" : "x=y; Expires=not-a-date; Max-Age=77");

        expiry("canonical", "Sun, 01 Jan 2040 12:30:45 GMT", 2209033845L);
        expiry("long names", "Sunday, 1-January-2040 12:30:45 GMT", 2209033845L);
        expiry("short year", "Sun, 01-Jan-40 12:30:45 GMT", 2209033845L);
        expiry("numeric zone", "Sun Jan 01 40 12:30:45 GMT-0500", 2209051845L);
        expiry("zoned full names", "Sunday January 1 2040 12:30:45 GMT +0130", 2209028445L);
        expiry("largest offset", "Sun Jan 01 2040 12:30:45 GMT+1400", 2208983445L);
        expiry("out-of-range offset", "Sun Jan 01 2040 12:30:45 GMT+1500", 2208979845L);
        expiry("nested GMT offset", "Sun Jan 01 2040 12:30:45 GMTGMT+02:30", 2209024845L);
        expiry("UTC zone", "Sun Jan 01 2040 12:30:45 GMTUTC", 2209033845L);
        expiry("Pacific standard", "Sun Jan 01 2040 12:30:45 GMTPST", 2209062645L);
        expiry("Pacific daylight in January", "Sun Jan 01 2040 12:30:45 GMTpDt", 2209059045L);
        expiry("Eastern long name", "Sun Jan 01 2040 12:30:45 GMT Eastern Standard Time", 2209051845L);
        expiry("Japan long name", "Sun Jan 01 2040 12:30:45 GMTJapan Standard Time", 2209001445L);
        expiry("Central European summer", "Sun Jan 01 2040 12:30:45 GMTCEST", 2209026645L);
        expiry("Newfoundland half hour", "Sun Jan 01 2040 12:30:45 GMTNewfoundland Standard Time", 2209046445L);
        expiry("Nepal Time", "Sun Jan 01 2040 12:30:45 GMTNepal Time", 2209013145L);
        expiry("Chatham Standard Time", "Sun Jan 01 2040 12:30:45 GMTChatham Standard Time", 2208987945L);
        expiry("Chatham Daylight Time", "Sun Jan 01 2040 12:30:45 GMTChatham Daylight Time", 2208984345L);
        expiry("Lord Howe Standard Time", "Sun Jan 01 2040 12:30:45 GMTLord Howe Standard Time", 2208996045L);
        expiry("Lord Howe Daylight Time", "Sun Jan 01 2040 12:30:45 GMTLord Howe Daylight Time", 2208994245L);
        expiry("Marquesas Time", "Sun Jan 01 2040 12:30:45 GMTMarquesas Time", 2209068045L);
        expiry("South Africa Standard Time", "Sun Jan 01 2040 12:30:45 GMTSouth Africa Standard Time", 2209026645L);
        expiry("India Standard Time", "Sun Jan 01 2040 12:30:45 GMTIndia Standard Time", 2209014045L);
        expiry("IST", "Sun Jan 01 2040 12:30:45 GMTIST", 2209026645L);
        expiry("Singapore Standard Time", "Sun Jan 01 2040 12:30:45 GMTSingapore Standard Time", 2209005045L);
        expiry("unknown zone", "Sun Jan 01 2040 12:30:45 GMTUnknown", 2209033845L);
        expiry("one-digit time", "Sun, 1 Jan 2040 2:3:4 GMT", 2208996184L);
        expiry("inner spaces", "Sun,  01 Jan 2040 12:30:45 GMT", 2209033845L);
        expiry("Unicode date digits", "Sun, \u0660\u0661 Jan \uff12\uff10\uff14\uff10 12:30:45 GMT", 2209033845L);
        expiry("two-digit pivot", "Tue, 01 Jan 69 12:30:45 GMT", 3124269045L);
        expiry("literal ancient year", "Sun, 01 Jan 0040 12:30:45 GMT", 2209033845L);
        expiry("five-digit year", "Sat, 01 Jan 10000 00:00:00 GMT", 253402300800L);
        expiry("offset with colon", "Sun Jan 01 2040 12:30:45 GMT+01:30", 2209028445L);
        expiry("GMT case", "Sun, 01 Jan 2040 12:30:45 gmt", 2209033845L);
        expiry("trailing text", "Sun, 01-Jan-2040 12:30:45 GMT trailing", 2209033845L);
        expiry("wrong weekday", "Fri, 01-Jan-2040 12:30:45 GMT", 2209033845L);
        expiry("out-of-range day", "Sun, 32-Jan-2040 12:30:45 GMT", 2209033845L);
        expiry("out-of-range clock", "Sun, 01-Jan-2040 24:30:45 GMT", 2209033845L);
    }

    private static String field(String value) {
        return value == null ? "null" : "[" + value + "]";
    }

    private static void parse(String label, String header) {
        try {
            List<HttpCookie> cookies = HttpCookie.parse(header);
            for (HttpCookie cookie : cookies) {
                System.out.println(label + " " + field(cookie.getName()) + " " + field(cookie.getValue())
                        + " " + field(cookie.getComment()) + " " + field(cookie.getCommentURL())
                        + " " + field(cookie.getDomain()) + " " + field(cookie.getPath())
                        + " " + field(cookie.getPortlist()) + " " + cookie.getMaxAge() + " " + cookie.getVersion()
                        + " " + cookie.getSecure() + " " + cookie.isHttpOnly() + " " + cookie.getDiscard());
            }
        } catch (IllegalArgumentException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName() + ": " + failure.getMessage());
        }
    }

    private static void expiry(String label, String date, long expected) {
        long before = System.currentTimeMillis() / 1000;
        HttpCookie cookie = HttpCookie.parse("value=future; Expires=" + date).get(0);
        long after = System.currentTimeMillis() / 1000;
        long age = cookie.getMaxAge();
        // JDK-8380549. Every valid date in this table is in the future.
        // Older JDKs treat unparseable dates as immediate expiry.
        if (age == 0 && Boolean.getBoolean("unjw.reference")) {
            System.out.println(label + " session false");
            return;
        }
        String outcome = age == -1 ? "session" : age == 0 ? "expired" : age > 0 && expected - after - 1 <= age && age <= expected - before
                ? "matches" : "different";
        System.out.println(label + " " + outcome + " " + cookie.hasExpired());
    }
}
