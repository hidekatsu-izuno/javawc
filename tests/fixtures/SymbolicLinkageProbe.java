package launch;

// Compile this type, then omit it from the deployment.
class Unavailable {
    static int field;
    static void call() {}
}

public class SymbolicLinkageProbe {
    private static Object use(int mode) {
        switch (mode) {
            case 0: return Missing.class;
            case 1: return new Missing();
            case 2: return Intermediate.class;
            case 3: return new Intermediate();
            case 4: return new Missing[0];
            case 5: return (Missing) new Object();
            case 6: return new Object() instanceof Missing;
            case 7: return Unavailable.field;
            case 8: Unavailable.call(); return null;
            default: return MissingInterface.class;
        }
    }

    public static void main(String[] args) {
        for (int mode = 0; mode < 10; mode++) {
            NoClassDefFoundError first = null;
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    use(mode);
                    throw new AssertionError("unexpected resolution");
                } catch (NoClassDefFoundError error) {
                    if (error == first) throw new AssertionError("reused throwable");
                    first = error;
                    System.out.println(mode + " " + attempt);
                    error.printStackTrace();
                }
            }
        }
    }
}
