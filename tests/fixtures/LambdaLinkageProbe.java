import java.util.List;
import java.util.function.Function;
import java.util.function.Predicate;
import java.util.function.Supplier;

public class LambdaLinkageProbe {
    static void describe(LinkageError error) {
        for (Throwable cause = error; cause != null; cause = cause.getCause()) {
            System.out.println(cause);
        }
    }

    static void test(String text) {
        Function<String, String> indirect = s -> s.stripIndent();
        System.out.println("created lambda");
        try {
            System.out.println(indirect.apply(text));
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<String> optional = OptionalTarget::value;
            throw new AssertionError("unexpected optional method handle");
        } catch (LinkageError e) { describe(e); }
        try {
            Predicate<String> blank = String::isBlank;
            System.out.println("created blank");
            System.out.println(blank.test(text));
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<String> strip = text::stripIndent;
            System.out.println("created strip");
            System.out.println(strip.get());
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<List<String>> factory = List::of;
            System.out.println("created factory");
            System.out.println(factory.get().size());
        } catch (LinkageError e) { describe(e); }
        try {
            Function<List<String>, String> first = List::getFirst;
            System.out.println("created first");
            System.out.println(first.apply(java.util.Collections.singletonList(text)));
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<Target> construct = Target::new;
            throw new AssertionError("unexpected construct method handle");
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<String> missing = Target::removed;
            throw new AssertionError("unexpected missing method handle");
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<String> serial = (Supplier<String> & java.io.Serializable) Target::removed;
            throw new AssertionError("unexpected serial method handle");
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<String> changed = Target::changed;
            throw new AssertionError("unexpected changed method handle");
        } catch (LinkageError e) { describe(e); }
        try {
            Function<Target, String> instance = Target::instance;
            throw new AssertionError("unexpected virtual method handle");
        } catch (LinkageError e) { describe(e); }
        try {
            Supplier<String> hidden = Target::hidden;
            throw new AssertionError("unexpected hidden method handle");
        } catch (LinkageError e) { describe(e); }
    }

    public static void main(String[] args) {
        test("first");
        test("second");
    }
}
