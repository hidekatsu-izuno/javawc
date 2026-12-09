import java.lang.annotation.Annotation;
import java.lang.annotation.ElementType;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedArrayType;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.AnnotatedWildcardType;
import java.lang.reflect.Type;
import java.util.Arrays;
import java.util.List;

public class AnnotatedTypeValueProbe<T> {
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE_USE)
    @Repeatable(Marks.class)
    @interface Mark { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE_USE)
    @interface Marks { Mark[] value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @interface Rich {
        int z();
        int a();
        byte b() default (byte) 255;
        char ch() default '"';
        double d() default -1.0 / 0.0;
        float f() default 0.0f / 0.0f;
        long l() default 3;
        String text() default "café\\name'\"";
        Class<?>[] classes() default { int.class, Runnable.class, AnnotatedTypeValueProbe.Inner[].class };
        Label[] labels() default { Label.SPECIAL, Label.PLAIN };
        Label mode() default Label.SPECIAL;
    }

    enum Label {
        SPECIAL {
            public String toString() {
                calls++;
                return "shown-" + calls;
            }
        },
        PLAIN
    }

    @Rich(z = 5, a = 2)
    public @Mark("element") String @Mark("first") [] @Mark("second") [] array;
    public @Mark("element") String @Mark("second") [] @Mark("first") [] swappedArray;
    public @Mark("one") @Mark("repeat") int integer;
    public @Mark("use") T variable;
    public @Mark("list") List<@Mark("wild") ? extends @Mark("bound") Number> upper;
    public @Mark("list") List<@Mark("wild") ? extends @Mark("other") Number> otherUpper;
    public List<? super @Mark("lower") String> lower;
    public List<?> any;
    public List<? extends @Mark("explicit") Object> explicitObject;
    public @Mark("owner") AnnotatedTypeValueProbe<@Mark("old") String>
            .@Mark("inner") Inner<@Mark("inner arg") Integer> nested;
    public @Mark("owner") AnnotatedTypeValueProbe<@Mark("new") String>
            .@Mark("inner") Inner<@Mark("inner arg") Integer> otherNested;

    public class Inner<U> {}

    static int calls;

    private static AnnotatedType read(String name) throws Exception {
        return AnnotatedTypeValueProbe.class.getField(name).getAnnotatedType();
    }

    private static int extraHash(AnnotatedType value) {
        if (value instanceof AnnotatedArrayType) {
            return ((AnnotatedArrayType) value).getAnnotatedGenericComponentType().hashCode();
        }
        if (value instanceof AnnotatedParameterizedType) {
            return Arrays.hashCode(((AnnotatedParameterizedType) value).getAnnotatedActualTypeArguments());
        }
        if (value instanceof AnnotatedWildcardType) {
            AnnotatedWildcardType wildcard = (AnnotatedWildcardType) value;
            return Arrays.hashCode(wildcard.getAnnotatedLowerBounds())
                    ^ Arrays.hashCode(wildcard.getAnnotatedUpperBounds());
        }
        return 0;
    }

    public static void main(String[] args) throws Exception {
        boolean structural = args.length != 0;
        for (String name : new String[] {
            "array", "integer", "variable", "upper", "lower", "any", "explicitObject", "nested"
        }) {
            AnnotatedType value = read(name);
            AnnotatedType copy = read(name);
            System.out.println(value.equals(value));
            System.out.println(value.equals(copy));
            System.out.println(value.equals(null));
            if (structural) {
                AnnotatedType owner = (AnnotatedType) AnnotatedType.class.getMethod("getAnnotatedOwnerType")
                        .invoke(value);
                int expected = value.getType().hashCode() ^ Arrays.hashCode(value.getAnnotations())
                        ^ (31 + (owner == null ? 0 : owner.hashCode())) ^ extraHash(value);
                System.out.println(value.hashCode() == expected);
                System.out.println(value.hashCode() == copy.hashCode());
                System.out.println(value.toString());
            } else {
                String text = value.toString();
                System.out.println(text.substring(0, text.indexOf('@')));
                System.out.println(value.hashCode() == System.identityHashCode(value));
            }
        }
        System.out.println(read("array").equals(read("swappedArray")));
        System.out.println(read("upper").equals(read("otherUpper")));
        System.out.println(read("nested").equals(read("otherNested")));
        if (structural) {
            AnnotatedWildcardType wildcard = (AnnotatedWildcardType) ((AnnotatedParameterizedType) read("any"))
                    .getAnnotatedActualTypeArguments()[0];
            System.out.println(wildcard.hashCode() == (wildcard.getType().hashCode()
                    ^ Arrays.hashCode(wildcard.getAnnotations()) ^ 31 ^ extraHash(wildcard)));
            final AnnotatedType plain = wildcard.getAnnotatedUpperBounds()[0];
            AnnotatedType custom = new AnnotatedType() {
                public Type getType() { return Object.class; }
                public <A extends Annotation> A getAnnotation(Class<A> type) { return null; }
                public Annotation[] getAnnotations() { return new Annotation[0]; }
                public Annotation[] getDeclaredAnnotations() { return getAnnotations(); }
            };
            System.out.println(plain.equals(custom));
        }

        Rich rich = AnnotatedTypeValueProbe.class.getField("array").getAnnotation(Rich.class);
        System.out.println(calls);
        System.out.println(rich.toString());
        System.out.println(rich.toString());
        System.out.println(calls);
    }
}
