import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodType;
import java.util.Arrays;
import java.util.List;
import static java.lang.foreign.FunctionDescriptor.*;
import static java.lang.foreign.MemoryLayout.*;
import static java.lang.foreign.ValueLayout.*;

public class ForeignDescriptorProbe {
    private static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void describe(FunctionDescriptor descriptor) {
        MethodType method = descriptor.toMethodType();
        if (descriptor.hashCode() != java.util.Objects.hash(
                descriptor.argumentLayouts(), descriptor.returnLayout().orElse(null)))
            throw new AssertionError("descriptor hash");
        System.out.println(descriptor + " " + method.toMethodDescriptorString() + " "
                + descriptor.returnLayout().orElse(null) + " "
                + descriptor.argumentLayouts().size() + " " + method.parameterCount());
    }

    private static void compare(FunctionDescriptor left, Object right) {
        boolean equal = left.equals(right);
        System.out.println(equal + " " + (right != null && right.equals(left)) + " "
                + (!equal || left.hashCode() == right.hashCode()));
    }

    private static void transformations() {
        MemoryLayout result = JAVA_INT.withName("result");
        MemoryLayout[] arguments = {JAVA_LONG, JAVA_BYTE};
        FunctionDescriptor original = of(result, arguments);
        arguments[0] = JAVA_BOOLEAN;
        List<MemoryLayout> layouts = original.argumentLayouts();
        System.out.println((layouts == original.argumentLayouts()) + " " + (layouts.get(0) == JAVA_LONG)
                + " " + (original.returnLayout().get() == result));
        attempt(() -> layouts.add(JAVA_BYTE));
        attempt(() -> layouts.set(1, JAVA_FLOAT));
        attempt(layouts::clear);

        MemoryLayout[] extra = {JAVA_SHORT, JAVA_CHAR};
        FunctionDescriptor inserted = original.insertArgumentLayouts(1, extra);
        FunctionDescriptor appended = original.appendArgumentLayouts(extra);
        extra[1] = JAVA_FLOAT;
        describe(inserted);
        describe(appended);
        describe(inserted.insertArgumentLayouts(0, JAVA_DOUBLE));
        // A covariant array must not become the destination for a mixed signature.
        java.lang.foreign.ValueLayout.OfInt[] ints = {JAVA_INT, JAVA_INT_UNALIGNED};
        var mixed = original.insertArgumentLayouts(1, ints);
        ints[0] = JAVA_INT_UNALIGNED;
        describe(mixed);
        System.out.println((mixed.argumentLayouts().get(1) == JAVA_INT) + " "
                + (mixed.argumentLayouts().get(2) == JAVA_INT_UNALIGNED));
        compare(appended, original.insertArgumentLayouts(2, JAVA_SHORT, JAVA_CHAR));
        compare(inserted, appended);
        compare(original, original.appendArgumentLayouts());
        compare(original, original.insertArgumentLayouts(0));
        compare(original, of(JAVA_INT.withName(new String("result")), JAVA_LONG, JAVA_BYTE));
        compare(original, of(JAVA_INT, JAVA_LONG, JAVA_BYTE));
        compare(original, of(result, JAVA_LONG_UNALIGNED, JAVA_BYTE));
        compare(original, of(result, JAVA_LONG, JAVA_BYTE.withName("x")));
        compare(original, null);
        compare(original, "descriptor");

        FunctionDescriptor dropped = original.dropReturnLayout();
        describe(dropped);
        compare(dropped, ofVoid(JAVA_LONG, JAVA_BYTE));
        compare(dropped, dropped.dropReturnLayout());
        compare(original, dropped.changeReturnLayout(result));
        compare(original, dropped);
        describe(original.changeReturnLayout(JAVA_DOUBLE));
        describe(original);
    }

    private static void carriers() {
        describe(ofVoid());
        describe(of(JAVA_BOOLEAN));
        describe(ofVoid(JAVA_BOOLEAN, JAVA_BYTE, JAVA_SHORT, JAVA_CHAR,
                JAVA_INT, JAVA_LONG, JAVA_FLOAT, JAVA_DOUBLE));
        var row = sequenceLayout(3, JAVA_INT).withName("row");
        var nested = sequenceLayout(2, paddingLayout(5));
        var header = structLayout(JAVA_BYTE, paddingLayout(3), JAVA_INT).withName("header");
        var number = unionLayout(JAVA_DOUBLE, JAVA_LONG);
        FunctionDescriptor sequence = of(row, JAVA_INT, nested, row);
        FunctionDescriptor group = of(header, JAVA_INT, number, row);
        describe(sequence);
        describe(group);
        describe(ofVoid(structLayout(), sequenceLayout(0, JAVA_DOUBLE)));
        describe(sequence.changeReturnLayout(nested));
        describe(sequence.dropReturnLayout().appendArgumentLayouts(header));
        compare(sequence, group);
        compare(sequence, of(sequenceLayout(3, JAVA_INT).withName("row"), JAVA_INT, nested, row));
        MethodType type = group.toMethodType();
        System.out.println((type.returnType() == MemorySegment.class) + " "
                + (type.parameterType(0) == int.class) + " " + (type.parameterType(1) == MemorySegment.class)
                + " " + type.equals(sequence.toMethodType()));
    }

    private static void invalid() {
        FunctionDescriptor one = ofVoid(JAVA_INT);
        MemoryLayout padding = paddingLayout(4);
        attempt(() -> of(null));
        attempt(() -> of(JAVA_BYTE, (MemoryLayout[]) null));
        attempt(() -> ofVoid((MemoryLayout[]) null));
        attempt(() -> ofVoid(JAVA_INT, null));
        attempt(() -> of(padding));
        attempt(() -> of(JAVA_INT, padding));
        attempt(() -> ofVoid(padding, null));
        attempt(() -> of(padding, (MemoryLayout) null));
        attempt(() -> one.changeReturnLayout(null));
        attempt(() -> one.changeReturnLayout(padding));
        attempt(() -> one.appendArgumentLayouts((MemoryLayout[]) null));
        attempt(() -> one.appendArgumentLayouts((MemoryLayout) null));
        attempt(() -> one.appendArgumentLayouts(padding));
        attempt(() -> one.insertArgumentLayouts(-1, JAVA_BYTE));
        attempt(() -> one.insertArgumentLayouts(2));
        attempt(() -> one.insertArgumentLayouts(2, (MemoryLayout[]) null));
        attempt(() -> one.insertArgumentLayouts(1, (MemoryLayout[]) null));
        attempt(() -> one.insertArgumentLayouts(1, JAVA_BYTE, null));
        attempt(() -> one.insertArgumentLayouts(0, padding));
        describe(one);
        try { one.insertArgumentLayouts(-3, JAVA_INT); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { of(padding.withName("ret")); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { one.appendArgumentLayouts(padding, paddingLayout(8)); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }

        // Creating the descriptor is legal even when its carrier slots exceed
        // the JVM method type limit. Only conversion checks the slot count.
        MemoryLayout[] wide = new MemoryLayout[128];
        Arrays.fill(wide, JAVA_LONG);
        FunctionDescriptor tooWide = ofVoid(wide);
        System.out.println(tooWide.argumentLayouts().size());
        attempt(tooWide::toMethodType);
        wide[127] = JAVA_INT;
        System.out.println(ofVoid(wide).toMethodType().parameterCount());
    }

    public static void main(String[] args) {
        transformations();
        carriers();
        invalid();
    }
}
