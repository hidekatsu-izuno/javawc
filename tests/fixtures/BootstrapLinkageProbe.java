import java.lang.invoke.MethodHandles;

public class BootstrapLinkageProbe {
    private static int resolutions;

    public static Object argument(MethodHandles.Lookup caller, String name, Class<?> type) {
        resolutions++;
        return "resolved";
    }

    public static void main(String[] args) {
        System.out.println("started " + resolutions);
        for (int i = 0; i < 2; i++) {
            for (int n = 0; n < 9; n++) {
                try {
                    Object value;
                    switch (n) {
                        case 0: value = LinkageSites.missing(); break;
                        case 1: value = LinkageSites.descriptor(); break;
                        case 2: value = LinkageSites.extra(); break;
                        case 3: value = LinkageSites.tooFew(); break;
                        case 4: value = LinkageSites.noHandle(); break;
                        case 5: value = LinkageSites.cast(); break;
                        case 6: value = LinkageSites.many(); break;
                        case 7: value = LinkageSites.literal(); break;
                        default: value = LinkageSites.nested();
                    }
                    System.out.println(value);
                } catch (LinkageError failure) {
                    System.out.println(failure);
                    System.out.println(failure.getCause());
                }
                System.out.println(resolutions);
            }
        }
    }
}

class LinkageSites {
    static native Object missing();
    static native Object descriptor();
    static native Object extra();
    static native Object tooFew();
    static native Object noHandle();
    static native Object cast();
    static native Object many();
    static native Object literal();
    static native Object nested();
}
