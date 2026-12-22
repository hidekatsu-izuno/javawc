import jakarta.validation.*;
import jakarta.validation.constraints.NotNull;
import jakarta.validation.groups.Default;
import jakarta.validation.valueextraction.*;
import java.lang.annotation.*;
import java.util.*;

// Jakarta Validation 3.1 §§5.4.2, 5.7 and 6.1.3.1. Count evaluations as
// well as failures: a Set alone can hide a repeated ConstraintValidator call.
public class ValidationSharedSequenceProbe {
    interface A {}
    interface B {}
    interface C {}
    interface D {}
    @GroupSequence({A.class, B.class}) interface Left {}
    @GroupSequence({A.class, C.class}) interface Right {}
    @GroupSequence({Left.class, D.class}) interface Nested {}
    @GroupSequence({B.class, C.class}) interface Later {}

    @Target({ElementType.FIELD, ElementType.METHOD, ElementType.PARAMETER, ElementType.TYPE_USE})
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Count.class)
    public @interface Check {
        String message() default "checked";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Count implements ConstraintValidator<Check,String> {
        static int calls;
        public boolean isValid(String value, ConstraintValidatorContext context) {
            calls++;
            return value != null;
        }
    }
    static class Row {
        @Check(groups=A.class) String first;
        @NotNull(groups=B.class) String b;
        @NotNull(groups=C.class) String c;
        @NotNull(groups=D.class) String d;
        @NotNull String plain;
        @Check(groups=A.class) public String run(@Check(groups=A.class) String value) {
            throw new AssertionError();
        }
    }
    static class Parent {
        @Valid Row first;
        @Valid Row second;
        @Valid List<Row> rows;
        Parent(Row item) {
            first = second = item;
            rows = List.of(item, item);
        }
    }
    static class Multiple {
        @Check(groups={A.class,B.class}) String value;
        List<@Check(groups={A.class,B.class}) String> elements = Arrays.asList(null, "ok");
    }
    static class Pair<T> {
        T first;
        T second;
    }
    public static class Pairs implements ValueExtractor<Pair<@ExtractedValue ?>> {
        public void extractValues(Pair<?> pair, ValueReceiver receiver) {
            receiver.indexedValue("item", 0, pair.first);
            receiver.indexedValue("item", 1, pair.second);
        }
    }
    static class Extracted {
        @Check(groups={A.class,B.class}) String shared = "ok";
        Pair<@Check(groups=A.class) String> pair = new Pair<>();
        @NotNull(groups=C.class) String last;
    }
    static void expect(int calls, Set<? extends ConstraintViolation<?>> failures, String... expected) {
        List<String> paths = new ArrayList<>();
        for (var f : failures) paths.add(f.getPropertyPath().toString());
        Collections.sort(paths);
        Arrays.sort(expected);
        if (calls != Count.calls || !paths.equals(Arrays.asList(expected)))
            throw new AssertionError(Count.calls + " " + paths + " expected " + calls + " " + Arrays.toString(expected));
        Count.calls = 0;
    }
    public static void main(String[] args) throws Exception {
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var v = factory.getValidator();
            Row row = new Row();
            expect(1, v.validate(row, Left.class, Right.class), "first");
            expect(1, v.validate(row, Right.class, Left.class, Default.class), "first","plain");
            expect(1, v.validate(row, Left.class, A.class), "first");
            expect(1, v.validate(row, Left.class, B.class), "first", "b");
            expect(1, v.validate(row, Nested.class, Left.class), "first");
            expect(1, v.validateProperty(row, "first", Left.class, Right.class), "first");
            expect(1, v.validateValue(Row.class, "first", null, Left.class, Right.class), "first");
            expect(4, v.validate(new Parent(row), Left.class, Right.class),
                    "first.first","second.first","rows[0].first","rows[1].first");
            var method = Row.class.getMethod("run",String.class);
            var exec = v.forExecutables();
            expect(1, exec.validateParameters(row,method,new Object[]{null},Left.class,Right.class),"run.arg0");
            expect(1, exec.validateReturnValue(row,method,null,Left.class,Right.class),"run.<return value>");
            row.first = "ok";
            expect(1, v.validate(row, Left.class, Right.class), "b","c");
            expect(1, v.validate(row, Left.class, Nested.class), "b");
            expect(1, v.validate(row, Nested.class, Left.class), "b");
            expect(3, v.validate(new Multiple(), Left.class, Later.class), "value","elements[0].<list element>");
            Multiple good = new Multiple();
            good.value = "ok";
            good.elements = List.of("x","y");
            expect(3, v.validate(good, Left.class));
            expect(3, v.validate(good, Left.class, Later.class));
            // A success immediately followed by two callback failures must
            // remain successful in B, so Later can still reach C.
            var withPairs = factory.usingContext().addValueExtractor(new Pairs()).getValidator();
            Extracted extracted = new Extracted();
            expect(3, withPairs.validate(extracted, Left.class, Later.class),
                    "pair[0].item", "pair[1].item", "last");
            expect(3, withPairs.validate(extracted, Left.class, Right.class),
                    "pair[0].item", "pair[1].item");
            extracted.pair.first = extracted.pair.second = "ok";
            expect(3, withPairs.validate(extracted, Left.class, Right.class), "last");
            System.out.println("PASS shared sequence constraints");
        }
    }
}
