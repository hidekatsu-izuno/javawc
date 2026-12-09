import java.io.Serializable;
import java.lang.annotation.*;
import java.lang.reflect.*;
import java.util.List;

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE_USE)
@Repeatable(Tags.class)
@interface Tag { String value(); }
@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE_USE)
@interface Tags { Tag[] value(); }

public class AnnotatedProbe<T extends @Tag("interface bound") Runnable & @Tag("second bound") Serializable>
        extends @Tag("super") Parent<@Tag("super argument") String>
        implements @Tag("implemented") Runnable {
    public @Tag("element") List<@Tag("wildcard") ? extends @Tag("wildcard bound") String>
        @Tag("first dimension") [] @Tag("second dimension") [] field;
    public @Tag("simple") @Tag("repeat") int number;
    public @Tag("variable") T variable;
    public @Tag("base owner") Outer<@Tag("owner argument") String>
        .@Tag("inner") Inner<@Tag("inner argument") String> nested;
    public Outer.@Tag("static") Nested<String> nestedStatic;
    public List<? super @Tag("lower") String> lower;
    public void run() {}
    public <U extends @Tag("class bound") Number> @Tag("return") U method(
            @Tag("argument") String value) throws @Tag("throws") Exception { return null; }

    public class Inner {
        public @Tag("constructor") Inner(@Tag("constructor argument") int arg) {}
    }

    static void print(AnnotatedType type) {
        Tag annotation = type.getAnnotation(Tag.class);
        System.out.println(annotation == null ? "-" : annotation.value());
    }

    public static void main(String[] args) throws Exception {
        Class<?> type = AnnotatedProbe.class;
        AnnotatedType parent = type.getAnnotatedSuperclass();
        print(parent);
        print(((AnnotatedParameterizedType) parent).getAnnotatedActualTypeArguments()[0]);
        print(type.getAnnotatedInterfaces()[0]);
        System.out.println(Object.class.getAnnotatedSuperclass() == null);
        System.out.println(String[].class.getAnnotatedSuperclass() == null);
        System.out.println(String[].class.getAnnotatedInterfaces().length);
        System.out.println(int.class.getAnnotatedSuperclass() == null);

        AnnotatedType first = type.getField("field").getAnnotatedType();
        print(first);
        AnnotatedType second = ((AnnotatedArrayType) first).getAnnotatedGenericComponentType();
        print(second);
        AnnotatedParameterizedType element = (AnnotatedParameterizedType)
                ((AnnotatedArrayType) second).getAnnotatedGenericComponentType();
        print(element);
        AnnotatedWildcardType wildcard = (AnnotatedWildcardType) element.getAnnotatedActualTypeArguments()[0];
        print(wildcard);
        print(wildcard.getAnnotatedUpperBounds()[0]);
        System.out.println(wildcard.getAnnotatedLowerBounds().length);
        AnnotatedType number = type.getField("number").getAnnotatedType();
        System.out.println(number.getAnnotations().length);
        for (Tag tag : number.getAnnotationsByType(Tag.class)) System.out.println(tag.value());
        AnnotatedTypeVariable variable = (AnnotatedTypeVariable) type.getField("variable").getAnnotatedType();
        print(variable);
        print(variable.getAnnotatedBounds()[0]);
        print(type.getTypeParameters()[0].getAnnotatedBounds()[1]);

        Method method = type.getMethod("method", String.class);
        print(method.getAnnotatedReturnType());
        print(method.getAnnotatedParameterTypes()[0]);
        print(method.getParameters()[0].getAnnotatedType());
        print(method.getAnnotatedExceptionTypes()[0]);
        print(method.getTypeParameters()[0].getAnnotatedBounds()[0]);

        AnnotatedParameterizedType nested = (AnnotatedParameterizedType) type.getField("nested").getAnnotatedType();
        print(nested);
        print(nested.getAnnotatedActualTypeArguments()[0]);
        AnnotatedType nestedStatic = type.getField("nestedStatic").getAnnotatedType();
        print(nestedStatic);
        if (args.length > 0) {
            nestedOwner(nested);
            nestedOwner(nestedStatic);
        }
        AnnotatedWildcardType lower = (AnnotatedWildcardType) ((AnnotatedParameterizedType)
            type.getField("lower").getAnnotatedType()).getAnnotatedActualTypeArguments()[0];
        print(lower.getAnnotatedUpperBounds()[0]);
        print(lower.getAnnotatedLowerBounds()[0]);
        Constructor<?> ctor = AnnotatedProbe.Inner.class.getConstructor(AnnotatedProbe.class, int.class);
        print(ctor.getAnnotatedReturnType());
        print(ctor.getAnnotatedParameterTypes()[0]);
        print(ctor.getAnnotatedParameterTypes()[1]);
    }

    static void nestedOwner(AnnotatedType type) throws Exception {
        Method get = AnnotatedType.class.getMethod("getAnnotatedOwnerType");
        AnnotatedType owner = (AnnotatedType) get.invoke(type);
        print(owner);
        if (owner instanceof AnnotatedParameterizedType) {
            print(((AnnotatedParameterizedType) owner).getAnnotatedActualTypeArguments()[0]);
        }
    }
}

class Parent<T> {}
class Outer<T> {
    class Inner<U> {}
    static class Nested<U> {}
}
