package evolution;

import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Supplier;

public class LambdaHierarchyProbe {
    interface Sink<T extends Parent> { void accept(T arg); }
    interface Source<T extends Parent> { T get(); }

    static void child(Child value) { System.out.println("child"); }
    static void take(Parent value) {}
    static void array(Parent[] values) {}
    static void both(int n, Parent value) {}
    static void tagged(Tag value) {}
    static void show(LinkageError error) {
        System.out.println(error);
        System.out.println(error.getCause());
    }

    public static void main(String[] args) {
        for (int i = 0; i < 2; i++) {
            try {
                Sink<Child> sink = LambdaHierarchyProbe::child;
                sink.accept(null);
            } catch (LinkageError e) { show(e); }
            try {
                Source<Child> source = Child::new;
                System.out.println("source");
            } catch (LinkageError e) { show(e); }
            try {
                BiConsumer<Parent, Child> use = Parent::use;
                System.out.println("use");
            } catch (LinkageError e) { show(e); }
            try {
                Consumer<Child> use = new Parent()::use;
                System.out.println("bound use");
            } catch (LinkageError e) { show(e); }
            try {
                Consumer<Child> take = LambdaHierarchyProbe::take;
                System.out.println("take");
            } catch (LinkageError e) { show(e); }
            try {
                Function<Child, String> name = Parent::name;
                System.out.println("name");
            } catch (LinkageError e) { show(e); }
            try {
                Supplier<String> name = new Child()::name;
                System.out.println("bound name");
            } catch (LinkageError e) { show(e); }
            try {
                BiConsumer<Integer, Child> both = LambdaHierarchyProbe::both;
                System.out.println("both");
            } catch (LinkageError e) { show(e); }
            try {
                Consumer<Child[]> array = LambdaHierarchyProbe::array;
                System.out.println("array");
            } catch (LinkageError e) { show(e); }
            try {
                Consumer<Child> tagged = LambdaHierarchyProbe::tagged;
                System.out.println("tagged");
            } catch (LinkageError e) { show(e); }
        }
    }
}

interface Tag {}
class Parent implements Tag {
    void use(Parent value) {}
    String name() { return "parent"; }
}
