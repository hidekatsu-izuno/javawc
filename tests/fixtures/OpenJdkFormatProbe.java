import java.io.*;
import java.math.RoundingMode;
import java.text.*;
import java.util.*;

public class OpenJdkFormatProbe {
    interface Check { boolean run() throws Exception; }
    static int failures;
    static void check(int id, Check check) {
        boolean ok = false;
        try { ok = check.run(); } catch (Exception e) { System.out.println(e); }
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
        if (!ok) failures++;
    }
    static class Sink implements Appendable {
        IOException error = new IOException("write");
        public Appendable append(char c) throws IOException { throw error; }
        public Appendable append(CharSequence s) throws IOException { throw error; }
        public Appendable append(CharSequence s, int start, int end) throws IOException { throw error; }
    }
    static boolean collation(String text, boolean reverse) {
        RuleBasedCollator c = (RuleBasedCollator)Collator.getInstance(Locale.US);
        CollationElementIterator it = c.getCollationElementIterator(text);
        int[] values = new int[32];
        int n = 0;
        for (int e; (e=it.next()) != CollationElementIterator.NULLORDER; ) {
            if (!reverse && it.previous() != e) return false;
            if (!reverse) return true;
            values[n++] = e;
        }
        while (n > 0) if (it.previous() != values[--n]) return false;
        return it.previous() == CollationElementIterator.NULLORDER;
    }
    public static void main(String[] args) {
        check(7118416, () -> {
            Sink sink = new Sink();
            Formatter f = new Formatter(sink, Locale.US);
            Formattable value = (out, flags, width, precision) -> out.format("text");
            f.format(Locale.FRANCE, "%s", value);
            return f.ioException() == sink.error;
        });
        check(7086649, () -> String.format(Locale.US, "%.0g", 0.0).equals("0"));
        check(6783209, () -> String.format(Locale.US, "%3%").equals("  %"));
        check(8174722, () -> {
            DecimalFormat d = new DecimalFormat("0.00", DecimalFormatSymbols.getInstance(Locale.US));
            d.setRoundingMode(RoundingMode.UP);
            return d.format(0.0001).equals("0.01");
        });
        check(4962223, () -> {
            Calendar c = Calendar.getInstance(new Locale("th", "TH"));
            System.out.println(c.getCalendarType() + " " + c.getMaximum(Calendar.YEAR));
            return c.getMaximum(Calendar.YEAR) == 292278994 + 543;
        });
        check(4820932, () -> {
            SimpleDateFormat d = new SimpleDateFormat("yyyyMMddHH.mmss'0'", Locale.US);
            return d.format(d.parse("2003011419.30460")).equals("2003011419.30460");
        });
        check(8368161, () -> {
            MessageFormat m = new MessageFormat("{0}");
            try { m.setFormat(-1, new DecimalFormat()); return false; }
            catch (ArrayIndexOutOfBoundsException e) {
                System.out.println(e.getMessage());
                return e.getMessage() == null || !e.getMessage().contains("length 10");
            }
        });
        check(8071862, () -> {
            Collator c = Collator.getInstance(new Locale("lt"));
            return Integer.signum(c.compare("yi","iy")) == Integer.signum(c.getCollationKey("yi").compareTo(c.getCollationKey("iy")));
        });
        check(6628916, () -> collation("x漢😀", true));
        check(6603190, () -> collation("漢", false));
        check(8259896, () -> Arrays.equals(Base64.getMimeDecoder().decode("YQ=\r\n="), new byte[]{97}));
        check(8178116, () -> {
            Scanner s = new Scanner("abaab");
            return "a".equals(s.findWithinHorizon("a*", 0)) && "".equals(s.findWithinHorizon("a*", 0))
                && "aa".equals(s.findWithinHorizon("a*", 0));
        });
        check(8176371, () -> {
            Scanner s = new Scanner(new String(new char[1022]).replace('\0','x') + ";;;").useDelimiter(";");
            int n = 0;
            while (s.hasNext() && n < 5) { s.next(); n++; }
            return n == 3;
        });
        check(8028387, () -> new Scanner(new String(new char[2048])).useDelimiter("\\z").next().length() == 2048);
        check(6988771, () -> {
            Scanner s = new Scanner(new String(new char[1020]).replace('\0','x') + " abcdef");
            s.next(); s.next();
            return s.match().start() == 1021;
        });
        if (failures != 0) throw new AssertionError(failures);
    }
}
