import java.util.ArrayList;
import java.util.List;
import java.util.FormatProcessor;
import java.util.Locale;
import static java.util.FormatProcessor.FMT;
import static java.lang.StringTemplate.*;

class StringTemplateProbe {
    static StringTemplate sample(int n) {
        return RAW."answer=\{n}, missing=\{(String)null}";
    }

    public static void main(String[] args) {
        // Longs consume two slots each, exceeding javac's template argument limit.
        var large = RAW."""
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            \{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\{1L}\
            """;
        System.out.println(large.getClass());
        System.out.println(large.values().size());
        System.out.println(large.interpolate().length());
        var t = sample(42);
        System.out.println(t);
        System.out.println(t.fragments());
        System.out.println(t.values());
        System.out.println(t.interpolate());
        System.out.println(t.process(STR));
        System.out.println(t.process(RAW) == t);
        System.out.println(t.fragments() == sample(0).fragments());
        System.out.println(t.values() == t.values());
        Processor<String, RuntimeException> custom = s -> s.values().get(0) + ":" + s.interpolate();
        System.out.println(custom."value=\{args.length}");
        var count = Processor.of(s -> s.values().size());
        System.out.println(count."\{t} \{42}");
        var types = RAW."\{true}\{(byte)1}\{(short)2}\{'x'}\{3}\{4L}\{5.5f}\{6.25}\{args}";
        for (Object value : types.values()) System.out.println(value.getClass().getName());
        var mutable = new ArrayList<Object>(t.values());
        var copy = StringTemplate.of(t.fragments(), mutable);
        mutable.clear();
        System.out.println(copy);
        System.out.println(t.equals(sample(42)));
        System.out.println(t.equals(copy));
        System.out.println(copy.equals(t));
        System.out.println(t.hashCode());
        System.out.println(copy.hashCode());
        System.out.println(StringTemplate.combine());
        System.out.println(StringTemplate.combine(t) == t);
        System.out.println(StringTemplate.combine(t, StringTemplate.of(" + "), copy));
        System.out.println(StringTemplate.combine(List.of(t, copy)).interpolate());
        System.out.println(StringTemplate.of("plain"));
        System.out.println(StringTemplate.of("").values().contains(null));
        System.out.println(RAW.process(null));
        try { STR.process(null); } catch (NullPointerException ex) { System.out.println(ex.getClass()); }
        var single = new String("single");
        System.out.println(StringTemplate.interpolate(List.of(single), List.of()) == single);
        try { StringTemplate.interpolate(java.util.Arrays.asList(null, ""), List.of(1)); }
        catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
        System.out.println(FMT."x=%04d\{42}, \{args.length} %% \{true}");
        var format = FormatProcessor.create(Locale.ROOT);
        System.out.println(format."%04x\{255} \{(String)null}");
        try { format.process(StringTemplate.of("bad %d")); }
        catch (java.util.MissingFormatArgumentException ex) { System.out.println(ex.getFormatSpecifier()); }
        try { t.values().clear(); } catch (Exception ex) { System.out.println(ex.getClass()); }
        try { StringTemplate.of(List.of(), List.of()); } catch (Exception ex) { System.out.println(ex); }
        try { StringTemplate.interpolate(List.of(), List.of()); } catch (Exception ex) { System.out.println(ex); }
    }
}
