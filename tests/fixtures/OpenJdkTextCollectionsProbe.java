import java.util.*;
import java.math.RoundingMode;
import java.text.*;

public class OpenJdkTextCollectionsProbe {
    static int failures;

    static void check(int id, boolean ok) {
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
        if (!ok) failures++;
    }

    static boolean stale(Runnable operation) {
        try {
            operation.run();
            return false;
        } catch (ConcurrentModificationException expected) {
            return true;
        }
    }

    static void lists() {
        List<String> root = new ArrayList<>(Arrays.asList("a", "b", "c"));
        List<String> view = root.subList(0, 2);
        root.remove(0);
        boolean replace = stale(() -> view.replaceAll(x -> x + x));
        boolean append = stale(() -> view.addAll(Collections.emptyList()));
        boolean equals = stale(() -> view.equals(view));
        boolean nested = stale(() -> view.subList(0, 1));
        check(8401065, replace && append && equals && nested && root.equals(Arrays.asList("b", "c")));
        List<String> valid = new ArrayList<>(Arrays.asList("b", "c"));
        List<String> current = valid.subList(0, 1);
        current.replaceAll(x -> x + x);
        if (!current.equals(current) || !current.equals(Collections.singletonList("bb"))
                || current.addAll(Collections.emptyList()) || !valid.get(1).equals("c"))
            throw new AssertionError("valid view");
    }

    static void text() {
        String letter = "\ud801\udc00";
        String a = letter + "a", b = "\ud801" + letter, c = letter + "\u212a";
        Comparator<String> order = String.CASE_INSENSITIVE_ORDER;
        check(8392476, order.compare(a, b) > 0 && order.compare(b, c) < 0 && order.compare(a, c) < 0
                && !a.equalsIgnoreCase(b) && !b.equalsIgnoreCase(c)
                && !b.regionMatches(true, 0, a, 0, a.length()));
        try {
            String text = MessageFormat.format("{0,choice,0#foo|1#bar|2#Longer foo '{0}' {0} bar baz}", 2);
            String brace = MessageFormat.format("{0,choice,0#value '{' {0}}", 2);
            MessageFormat message = new MessageFormat("{0,choice,0#none|1#'{0}' and {1}}", Locale.US);
            String again = new MessageFormat(message.toPattern(), Locale.US).format(new Object[]{1, "ok"});
            check(8324779, text.equals("Longer foo {0} 2 bar baz") && brace.equals("value { 2")
                    && again.equals("{0} and ok") && new ChoiceFormat("0#'{0}'").format(0).equals("{0}"));
        } catch (IllegalArgumentException ex) { check(8324779, false); }
        DecimalFormat f = new DecimalFormat("0.00", DecimalFormatSymbols.getInstance(Locale.US));
        f.setRoundingMode(RoundingMode.UP);
        boolean up = "1.27".equals(f.format(1.26)) && "1.25".equals(f.format(1.25));
        f.setRoundingMode(RoundingMode.DOWN);
        boolean down = "1.23".equals(f.format(1.24));
        f.setRoundingMode(RoundingMode.FLOOR);
        boolean floor = "-1.27".equals(f.format(-1.26));
        f.setRoundingMode(RoundingMode.UNNECESSARY);
        boolean exact = "1.25".equals(f.format(1.25));
        try {
            f.format(1.26);
            exact = false;
        } catch (ArithmeticException expected) {}
        check(8057170, up && down && floor && exact);
        check(8066560, "12.22".equals(String.format(Locale.US, "%.2f", 12.225))
                && "-12.22".equals(String.format(Locale.US, "%.2f", -12.225))
                && "1.13".equals(String.format(Locale.US, "%.2f", 1.125))
                && "1.222e+01".equals(String.format(Locale.US, "%.3e", 12.225))
                && "12.22".equals(String.format(Locale.US, "%.4g", 12.225)));
    }

    public static void main(String[] args) {
        lists();
        text();
        if (failures != 0) throw new AssertionError(failures);
    }
}
