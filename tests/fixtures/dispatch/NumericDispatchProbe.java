// Equal method signatures and different zero signs must not share a dispatcher.
public class NumericDispatchProbe {
    static class Divider {
        double positive(double x) { return x / 0.0; }
        double negative(double x) { return x / -0.0; }
        int truncate(double x) { return (int) x; }
        int quotient(int x, int y) { return x / y; }
    }

    static class Reversed extends Divider {
        double positive(double x) { return x / -0.0; }
        double negative(double x) { return x / 0.0; }
    }

    static int calculate(Divider divider, int x) {
        int a = divider.truncate(divider.positive(x));
        int b = divider.truncate(divider.negative(x));
        int value = (a >>> 11) + (b >>> 23);
        try {
            return value + divider.quotient(Integer.MIN_VALUE, x);
        } catch (ArithmeticException expected) {
            return value + 33;
        }
    }

    public static int run(int x) {
        return calculate(new Divider(), x) * 17 + calculate(new Reversed(), x);
    }

    public static void main(String[] args) {
        System.out.println(run(Integer.parseInt(args[0])));
    }
}
