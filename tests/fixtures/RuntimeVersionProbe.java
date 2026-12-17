import java.lang.Runtime.Version;

public class RuntimeVersionProbe {
    public static void main(String[] args) {
        Version runtime = Runtime.version();
        System.out.println(runtime.version().get(0) == runtime.feature());
        String[] versions = {
            "11", "17.0.1", "25.1.2.3.0.5", "25.1.2.3.0.6",
            "25-ea", "25-ea-test", "25-ea+9", "25-ea+9-vendor", "25-ea+9-z",
            "25-01", "25-1", "25-999999999999999999999", "25-abc",
            "25", "25+0", "25+1", "25+1-foo", "25+-local"
        };
        for (String x : versions) {
            Version a = Version.parse(x);
            System.out.println(a.toString());
            System.out.println(a.version());
            System.out.println(a.pre());
            System.out.println(a.build());
            System.out.println(a.optional());
            System.out.println(a.hashCode());
            System.out.println(a.patch());
            for (String y : versions) {
                Version b = Version.parse(y);
                System.out.println(a.compareTo(b));
                System.out.println(a.compareToIgnoreOptional(b));
                System.out.println(a.equals(b));
                System.out.println(a.equalsIgnoreOptional(b));
                if (((Comparable<Version>) a).compareTo(b) != a.compareTo(b)) throw new AssertionError();
            }
        }
        try { runtime.version().clear(); } catch (UnsupportedOperationException e) { System.out.println("immutable"); }
        try { runtime.compareTo(null); } catch (NullPointerException e) { System.out.println("null"); }
        System.out.println(runtime.equalsIgnoreOptional("bad"));
        for (String bad : new String[]{"", "0", "1.0", "01", "1+", "1--bad", "1-ea+-x", "1+01", "2147483648", "1+2147483648"}) {
            try { System.out.println(Version.parse(bad)); }
            catch (IllegalArgumentException e) { System.out.println(e.getClass().getName()); }
        }
    }
}
