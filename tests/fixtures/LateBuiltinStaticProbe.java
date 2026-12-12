import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.math.BigDecimal;
import java.net.CookiePolicy;

public class LateBuiltinStaticProbe {
    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        for (String name : new String[] {"LateDecimal", "LateDecimalChild", "LateDecimalShadow", "LatePolicy"}) {
            try (InputStream in = LateBuiltinStaticProbe.class.getResourceAsStream("/" + name + ".bin")) {
                lookup.defineClass(in.readAllBytes());
            }
        }
        System.out.println("defined");
        BigDecimal value = LateDecimalChild.TEN;
        System.out.println("inherited " + (value == BigDecimal.TEN) + "/" + (value == LateDecimalChild.TEN));
        System.out.println("reverse " + (BigDecimal.ZERO == LateDecimal.ZERO));
        System.out.println("reflect " + (BigDecimal.class.getField("TEN").get(null) == value));
        System.out.println("interface " + (LatePolicy.ACCEPT_ALL == CookiePolicy.ACCEPT_ALL));
        System.out.println("shadow " + (LateDecimalShadow.TEN == BigDecimal.ZERO)
                + "/" + (LateDecimalChild.TEN == value));
    }
}

class LateDecimal extends BigDecimal {
    static { System.out.println("decimal initialized"); }
    LateDecimal() { super(0); }
}

class LateDecimalChild extends LateDecimal {
    static { System.out.println("child initialized"); }
}

class LateDecimalShadow extends LateDecimalChild {
    static final BigDecimal TEN = BigDecimal.ZERO;
}

interface LatePolicy extends CookiePolicy {}
