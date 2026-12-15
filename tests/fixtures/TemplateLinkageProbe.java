import java.util.FormatProcessor;
import java.util.Locale;
import static java.util.FormatProcessor.FMT;

public class TemplateLinkageProbe {
    static final FormatProcessor GERMAN = FormatProcessor.create(Locale.GERMANY);
    static int calls;
    static int next() { return ++calls; }

    static String plain(int i, String s) {
        return FMT."値=\{i}, %s\{s} %% \{true} \{(byte)-5} \{(short)7} \{'a'} \{5L} \{1.25f} \{-0.0}";
    }

    static String spec(int i, String s) {
        return FMT."(%%) %04d\{i} \{s} %X\{i}";
    }

    static String invalid(int variant) {
        return switch (variant) {
            case 1 -> FMT."%q\{next()}";
            case 2 -> FMT."%1$d\{next()}";
            case 3 -> FMT."%<d\{next()}";
            case 4 -> FMT."%-d\{next()}";
            case 5 -> FMT."%.3d\{next()}";
            default -> FMT."bad %d gap \{next()}";
        };
    }

    static void checkInvalid(int variant) {
        try {
            System.out.println(invalid(variant));
        } catch (Throwable failure) {
            System.out.println(failure.getClass());
            System.out.println(failure.getMessage());
            Throwable cause = failure.getCause();
            if (cause != null) {
                System.out.println(cause.getClass());
                System.out.println(cause.getMessage());
            }
            System.out.println(calls);
        }
    }

    public static void main(String[] args) {
        if (args.length > 0) {
            for (int mode = 0; mode < 2; ++mode) {
                int hash = 1;
                for (int j = 0; j < 5; ++j) {
                    long start = System.nanoTime();
                    for (int i = 0; i < 100; ++i) {
                        String result = mode == 0 ? plain(i, "test") : spec(i, "test");
                        hash = hash * 31 + result.hashCode();
                    }
                    long elapsed = System.nanoTime() - start;
                    System.out.println(mode + " " + hash + " " + elapsed);
                }
            }
            return;
        }
        System.out.println(plain(-23, null));
        System.out.println(plain(123, "a%b"));
        System.out.println(spec(42, "hi"));
        System.out.println(GERMAN."%08.2f\{42.5} / %d\{7}");
        System.out.println(FMT."%s\{next()}%n\{next()}");
        System.out.println(FMT."\{(Object)null} \{(Object)Integer.valueOf(12)}");
        for (int i = 0; i <= 5; ++i) {
            checkInvalid(i);
            checkInvalid(i);
        }
    }
}
