import java.io.*;
import java.nio.ByteBuffer;
import java.text.*;
import java.util.*;
import java.util.regex.Pattern;

public class OpenJdkFormatProbe {
    interface Check { boolean run() throws Exception; }
    static int failures;

    static void check(int id, Check check) {
        boolean ok = false;
        try {
            ok = check.run();
        } catch (Exception e) {
            System.out.println(e);
        }
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
        if (!ok) failures++;
    }

    static class Sink implements Appendable {
        IOException error = new IOException("write");
        public Appendable append(char c) throws IOException { throw error; }
        public Appendable append(CharSequence s) throws IOException { throw error; }
        public Appendable append(CharSequence s, int start, int end) throws IOException { throw error; }
    }

    static boolean formatter() {
        Sink sink = new Sink();
        Formatter f = new Formatter(sink, Locale.US);
        Formattable value = (out, flags, width, precision) -> out.format("text");
        f.format(Locale.FRANCE, "%s", value);
        if (f.ioException() != sink.error || !Locale.US.equals(f.locale())) return false;
        IOException first = sink.error;
        sink.error = new IOException("second");
        Formattable noop = (out, flags, width, precision) -> {};
        f.format(Locale.FRANCE, "%s", noop);
        if (f.ioException() != first) return false;
        f.format(Locale.FRANCE, "%s", value);
        return f.ioException() == sink.error;
    }

    static boolean calendar() {
        Calendar c = Calendar.getInstance(new Locale("th", "TH"));
        Calendar b = new Calendar.Builder().setCalendarType("buddhist").setInstant(0L).build();
        Calendar g = new GregorianCalendar(new Locale("th", "TH"));
        g.setTimeInMillis(0);
        c.setTimeInMillis(0);
        return "buddhist".equals(c.getCalendarType()) && g.getMaximum(Calendar.YEAR) == 292278994
                && c.get(Calendar.YEAR) == g.get(Calendar.YEAR) + 543
                && c.getMaximum(Calendar.YEAR) == g.getMaximum(Calendar.YEAR) + 543
                && b.getMaximum(Calendar.YEAR) == c.getMaximum(Calendar.YEAR)
                && b.getActualMaximum(Calendar.YEAR) == g.getActualMaximum(Calendar.YEAR) + 543
                && b.getLeastMaximum(Calendar.YEAR) == g.getLeastMaximum(Calendar.YEAR) + 543
                && b.getMaximum(Calendar.MONTH) == g.getMaximum(Calendar.MONTH);
    }

    static boolean dates() throws Exception {
        for (String pattern : new String[]{"yyyyMMddHH.mmss'0'", "yyyyMMddHH'0'mmss",
                "yyyyMMddHH'12'mmss", "yyyyMMddHH.mmss"}) {
            SimpleDateFormat d = new SimpleDateFormat(pattern, Locale.US);
            d.setTimeZone(TimeZone.getTimeZone("UTC"));
            d.setLenient(false);
            Date date = new Date(1042572646000L);
            if (!date.equals(d.parse(d.format(date)))) return false;
        }
        return true;
    }

    static boolean reverse() {
        RuleBasedCollator c = (RuleBasedCollator)Collator.getInstance(Locale.US);
        for (String text : new String[]{"漢", "😀", "x漢😀a"}) {
            CollationElementIterator it = c.getCollationElementIterator(text);
            int[] values = new int[32];
            int n = 0;
            for (int e; (e = it.next()) != CollationElementIterator.NULLORDER; ) values[n++] = e;
            while (n > 0) if (it.previous() != values[--n]) return false;
            if (it.previous() != CollationElementIterator.NULLORDER || it.getOffset() != 0) return false;
        }
        return true;
    }

    static boolean order() {
        String[] words = {"yi", "iy", "ai", "a", "æ", "é", "e", "e\u0301", "A"};
        for (Locale locale : new Locale[]{new Locale("lt"), Locale.FRANCE, Locale.US}) {
            Collator c = Collator.getInstance(locale);
            for (int level = Collator.PRIMARY; level <= Collator.IDENTICAL; level++) {
                c.setStrength(level);
                for (String a : words) for (String b : words) {
                    int direct = c.compare(a, b);
                    int keys = c.getCollationKey(a).compareTo(c.getCollationKey(b));
                    if (Integer.signum(direct) != Integer.signum(keys)) return false;
                }
            }
        }
        return true;
    }

    static boolean mime() throws Exception {
        Base64.Decoder m = Base64.getMimeDecoder();
        byte[] data = "YQ=\r\n=".getBytes("US-ASCII");
        if (!Arrays.equals(m.decode(data), new byte[]{97})) return false;
        if (m.decode(ByteBuffer.wrap(data)).get() != 97) return false;
        try (InputStream in = m.wrap(new ByteArrayInputStream(data))) {
            if (in.read() != 97 || in.read() != -1) return false;
        }
        try { Base64.getDecoder().decode(data); return false; }
        catch (IllegalArgumentException expected) {}
        for (String invalid : new String[]{"YQ=\r\n", "YQ=A="}) {
            try { m.decode(invalid); return false; }
            catch (IllegalArgumentException expected) {}
            try (InputStream in = m.wrap(new ByteArrayInputStream(invalid.getBytes("US-ASCII")))) {
                in.read();
                return false;
            } catch (IOException expected) {}
        }
        return true;
    }

    static boolean scanner() {
        Scanner s = new Scanner("abaab");
        for (String expected : new String[]{"a", "", "aa", "", ""}) {
            if (!expected.equals(s.findWithinHorizon("a*", 0))) return false;
        }
        if (s.findWithinHorizon("a*", 0) != null || s.findWithinHorizon("a*", 0) != null) return false;
        Scanner t = new Scanner(new StringReader("ba"));
        Pattern p = Pattern.compile("a*");
        if (!"".equals(t.findWithinHorizon(p, 0)) || !"a".equals(t.findWithinHorizon(p, 0))) return false;
        Scanner u = new Scanner("ba");
        return "".equals(u.findWithinHorizon("a*", 1)) && "b".equals(u.findWithinHorizon("b", 1));
    }

    public static void main(String[] args) {
        check(7118416, OpenJdkFormatProbe::formatter);
        check(4962223, OpenJdkFormatProbe::calendar);
        check(4820932, OpenJdkFormatProbe::dates);
        check(8071862, OpenJdkFormatProbe::order);
        check(6628916, OpenJdkFormatProbe::reverse);
        check(8259896, OpenJdkFormatProbe::mime);
        check(8178116, OpenJdkFormatProbe::scanner);
        if (failures != 0) throw new AssertionError(failures);
    }
}
