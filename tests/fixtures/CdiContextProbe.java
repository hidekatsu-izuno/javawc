import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.spi.AlterableContext;
import jakarta.enterprise.context.spi.Context;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import java.lang.annotation.Annotation;

public class CdiContextProbe {
    @interface Scope {}

    static final class Entry {
        final int id;
        Entry(int id) { this.id = id; }
    }

    static final class Creation implements CreationalContext<Entry> {
        Entry incomplete;
        int releases;

        public void push(Entry entry) { incomplete = entry; }
        public void release() { incomplete = null; releases++; }
    }

    static final class Factory implements Contextual<Entry> {
        int created;
        int destroyed;

        public Entry create(CreationalContext<Entry> creation) {
            Entry entry = new Entry(++created);
            creation.push(entry);
            return entry;
        }

        public void destroy(Entry entry, CreationalContext<Entry> creation) {
            if (((Creation) creation).incomplete != entry) throw new AssertionError();
            destroyed++;
            creation.release();
        }
    }

    // A single contextual key is sufficient to exercise both generic get overloads.
    static final class Slot implements AlterableContext {
        boolean active;
        Contextual<?> key;
        CreationalContext<?> creation;
        Object value;

        public boolean isActive() { return active; }
        public Class<? extends Annotation> getScope() { return Scope.class; }

        @SuppressWarnings("unchecked")
        public <T> T get(Contextual<T> bean) {
            if (!active) throw new ContextNotActiveException();
            return key == bean ? (T) value : null;
        }

        public <T> T get(Contextual<T> bean, CreationalContext<T> context) {
            T existing = get(bean);
            if (existing != null || context == null) return existing;
            if (key != null) throw new AssertionError();
            T instance = bean.create(context);
            key = bean;
            creation = context;
            value = instance;
            return instance;
        }

        @SuppressWarnings("unchecked")
        public void destroy(Contextual<?> bean) {
            if (key == bean) {
                ((Contextual<Object>) key).destroy(value, (CreationalContext<Object>) creation);
                key = null;
                creation = null;
                value = null;
            }
        }
    }

    public static void main(String[] args) {
        Slot slot = new Slot();
        Context context = slot;
        AlterableContext alterable = slot;
        Factory bean = new Factory();
        Creation creation = new Creation();
        if (context.getScope() != Scope.class || context.isActive()) throw new AssertionError();
        try {
            context.get(bean);
            throw new AssertionError();
        } catch (ContextNotActiveException expected) {
            System.out.println("inactive");
        }
        slot.active = true;
        if (!alterable.isActive() || context.get(bean, null) != null) throw new AssertionError();
        Entry first = context.get(bean, creation);
        if (first != creation.incomplete || first != context.get(bean)
                || alterable.get(bean, new Creation()) != first) throw new AssertionError();
        alterable.destroy(new Factory());
        if (context.get(bean) != first) throw new AssertionError();
        alterable.destroy(bean);
        alterable.destroy(bean);
        if (creation.incomplete != null || creation.releases != 1 || context.get(bean) != null)
            throw new AssertionError();
        Entry next = context.get(bean, new Creation());
        alterable.destroy(bean);
        System.out.println(first.id + "/" + next.id + "/" + bean.created + "/" + bean.destroyed);
        System.out.println(Context.class.isAssignableFrom(AlterableContext.class));
        System.out.println(Context.class.getDeclaredMethods().length + "/"
                + AlterableContext.class.getDeclaredMethods().length + "/"
                + Contextual.class.getDeclaredMethods().length + "/"
                + CreationalContext.class.getDeclaredMethods().length);
    }
}
