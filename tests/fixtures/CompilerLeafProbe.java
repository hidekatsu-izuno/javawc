import java.util.regex.Matcher;
import java.util.regex.Pattern;

public final class CompilerLeafProbe {
    static final class Node {
        final int value;
        final Node left;
        final Node right;

        Node(int value, Node left, Node right) {
            this.value = value;
            this.left = left;
            this.right = right;
        }
    }

    static Node tree(int depth, int seed) {
        if (depth == 0) return new Node(seed, null, null);
        return new Node(seed, tree(depth-1, seed*3), tree(depth-1, seed+5));
    }

    static int sum(Node node) {
        if (node == null) return 0;
        return node.value + sum(node.left) + sum(node.right);
    }

    static final int mix(int a, int b) { return (a - b) * 31 + 7; }
    static final int shift(int a) { return (a >>> 2) ^ 77; }
    static int order;
    static int take(int n) {
        order = order * 10 + n;
        return order;
    }
    static final int combine(int a, int b, int c) { return (a - b) * c + 9; }
    static final int divide(int a, int b) { return a / b; }

    static int parse(Matcher m, int i) {
        return Integer.parseInt(m.group(i));
    }

    static void whole(Matcher m) {
        try {
            System.out.println(Integer.parseInt(m.group()));
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
    }

    static void report(Matcher m, int i) {
        try {
            System.out.println(parse(m, i));
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
    }

    public static void main(String[] args) {
        System.out.println(sum(tree(13, 17)));
        System.out.println(shift(mix(Integer.MIN_VALUE, 123)));
        System.out.println(combine(take(1), take(2), take(3)));
        System.out.println(order);
        try {
            System.out.println(divide(1, 0));
        } catch (ArithmeticException expected) {
            System.out.println(expected.getStackTrace()[0].getMethodName());
        }
        // Reuse the pattern past the runtime's ASCII compilation threshold.
        // Repeated parsing must leave the Matcher and its offsets unchanged.
        Pattern digits = Pattern.compile("id=([0-9]+)");
        int total = 0;
        for (int i = 0; i < 32; i++) {
            Matcher d = digits.matcher("id=000173");
            if (!d.matches()) throw new AssertionError();
            total += parse(d, 1) + parse(d, 1);
            if (i == 31) {
                System.out.println(d.group(1));
                report(d, -1);
                report(d, 2);
            }
        }
        System.out.println(total);
        Pattern p = Pattern.compile("v=(.*)");
        for (String s : new String[] {"00123", "999999999", "123", "999999999", "2147483647", "2147483648",
                                      "-42", "+5", "", "12a", "１２３"}) {
            Matcher m = p.matcher("v=" + s);
            if (!m.matches()) throw new AssertionError();
            report(m, 1);
        }
        Pattern signed = Pattern.compile("([+-]?[0-9]*)");
        for (String s : new String[] {"0", "1", "+2147483647", "-2147483648", "2147483648",
                "-2147483649", "9999999999", "00000000001", "+", "-", "", "+0", "-0", "-00045"}) {
            Matcher number = signed.matcher(s);
            if (!number.matches()) throw new AssertionError();
            whole(number);
            report(number, 1);
        }
        whole(null);
        report(null, 1);
        Matcher m = p.matcher("v=123");
        report(m, 1);
        m.find();
        report(m, -1);
        report(m, 2);
        report(m, 1);
        Matcher optional = Pattern.compile("(a)?(123)").matcher("123");
        optional.matches();
        report(optional, 1);
        report(optional, 2);
        report(optional, 0);
    }
}
