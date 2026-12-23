import jakarta.el.ELException;
import jakarta.el.ELProcessor;

public class ElEnumComparisonProbe {
    public enum Phase {
        ZETA, ALPHA, SPECIAL { public String toString() { return "display"; } };
        public String toString() { return "display"; }
    }

    public static final class Minimum implements Comparable<Object> {
        public int compareTo(Object value) { return Integer.MIN_VALUE; }
    }

    public static void main(String[] args) {
        ELProcessor el = new ELProcessor();
        el.defineBean("first", Phase.ZETA);
        el.defineBean("second", Phase.ALPHA);
        if (args.length != 0) {
            // A constant-specific class is not the declaring enum. A negative
            // compareTo result need not be representable with the opposite sign.
            el.defineBean("special", Phase.SPECIAL);
            el.defineBean("minimum", new Minimum());
            el.defineBean("plain", new Object());
            for (String expr : new String[] {
                    "special eq 'SPECIAL'", "'SPECIAL' eq special", "special ne second",
                    "plain gt minimum", "plain ge minimum", "minimum lt plain"
            }) {
                if (!Boolean.TRUE.equals(el.eval(expr))) throw new AssertionError(expr);
            }
            return;
        }
        for (String expr : new String[] {
                "first eq 'ZETA'", "'ZETA' eq first", "first ne second",
                "first eq ''", "first eq 'ALPHA'", "first eq 'display'",
                "'missing' ne second", "first eq null", "first lt second",
                "second ge first"
        }) {
            try {
                System.out.println(expr + " -> " + el.eval(expr));
            } catch (ELException ex) {
                System.out.println(expr + " -> error");
            }
        }
    }
}
