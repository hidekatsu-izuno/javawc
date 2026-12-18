import java.util.*;

public class UtilConstructorProbe {
    static void verify(Throwable failure, Throwable cause) {
        System.out.println(failure.getMessage());
        if (failure.getCause() != cause) throw new AssertionError();
        try {
            failure.initCause(null);
            throw new AssertionError();
        } catch (IllegalStateException expected) {}
    }

    public static void main(String[] args) throws Exception {
        System.out.println(AbstractList.class.getDeclaredMethod("get", int.class).getModifiers());
        System.out.println(NavigableSet.class.getDeclaredMethod("iterator").getModifiers());
        System.out.println(Comparator.class.getDeclaredMethod("equals", Object.class).getModifiers());
        System.out.println(Objects.class.getDeclaredMethod("requireNonNull", Object.class).invoke(null, "x"));
        AbstractList<String> list = new AbstractList<String>() {
            public int size() { return 1; }
            public String get(int index) { return "entry"; }
        };
        System.out.println(list.get(0));
        NavigableSet<String> set = new TreeSet<>(list);
        System.out.println(set.iterator().next());
        Comparator<String> comparator = (a, b) -> a.compareTo(b);
        System.out.println(comparator.equals(comparator));

        Throwable cause = new Exception("original");
        verify(new ConcurrentModificationException(cause), cause);
        verify(new ConcurrentModificationException("changed", cause), cause);
        verify(new ConcurrentModificationException((Throwable) null), null);
        verify(new ServiceConfigurationError("service", cause), cause);
        System.out.println(ServiceConfigurationError.class.getConstructors().length);
        System.out.println(NoSuchElementException.class.getConstructors().length);
        System.out.println(IntSummaryStatistics.class.getConstructors().length);
        System.out.println(LongSummaryStatistics.class.getConstructors().length);
        System.out.println(IntSummaryStatistics.class.getConstructor().newInstance().getMin());
        System.out.println(LongSummaryStatistics.class.getConstructor().newInstance().getMax());
    }
}
