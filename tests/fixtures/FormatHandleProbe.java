import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodType;
import java.util.ArrayList;
import java.util.FormatProcessor;
import java.util.List;
import java.util.Locale;

public class FormatHandleProbe {
    static void invalid(List<String> fragments, MethodType type) {
        try {
            System.out.println(FormatProcessor.FMT.linkage(fragments, type).type());
        } catch (Throwable failure) {
            System.out.println(failure.getClass());
            System.out.println(failure.getMessage());
        }
    }

    public static void main(String[] args) throws Throwable {
        Class<?> linkage = StringTemplate.Processor.Linkage.class;
        System.out.println(linkage.isSealed());
        System.out.println(List.of(linkage.getPermittedSubclasses()).equals(List.of(FormatProcessor.class)));
        try {
            java.lang.reflect.Proxy.newProxyInstance(FormatHandleProbe.class.getClassLoader(),
                new Class<?>[] { linkage }, (proxy, method, arguments) -> null);
            throw new AssertionError("proxy implemented sealed Linkage");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getClass());
        }
        var parts = new ArrayList<>(List.of("x=%04d", ", ", "!"));
        StringTemplate.Processor.Linkage processor = FormatProcessor.FMT;
        MethodType type = MethodType.methodType(String.class, FormatProcessor.class, int.class, String.class);
        MethodHandle handle = processor.linkage(parts, type);
        parts.clear();
        invalid(List.of("%q", ""), type);
        invalid(List.of("%1$d", ""), type);
        invalid(List.of("%<d", ""), type);
        invalid(List.of("%d", "", ""), type.dropParameterTypes(2, 3));
        invalid(List.of("%d", ""), type);
        invalid(List.of("text"), MethodType.methodType(String.class));
        System.out.println(handle.type().equals(type));
        System.out.println((String) handle.invokeExact(FormatProcessor.FMT, 7, "plain"));
        System.out.println((String) handle.invokeExact((FormatProcessor)null, -1, (String)null));
        System.out.println(handle.invokeWithArguments(FormatProcessor.FMT, 12345, "again"));
        MethodHandle bound = handle.bindTo(FormatProcessor.FMT);
        System.out.println((String) bound.invokeExact(13, "bound"));
        var de = FormatProcessor.create(Locale.GERMANY);
        var money = de.linkage(List.of("EUR %.2f", ""), MethodType.methodType(Object.class, Object.class, double.class));
        System.out.println(money.type());
        System.out.println((String) money.invokeExact((Object)FormatProcessor.FMT, 1.25));
        try { de.linkage(null, type); } catch (NullPointerException e) { System.out.println("null fragments"); }
        try { de.linkage(List.of(""), null); } catch (NullPointerException e) { System.out.println("null type"); }
        try { de.linkage(List.of("bad %s"), type); } catch (IllegalArgumentException e) { System.out.println(e.getClass()); }
    }
}
