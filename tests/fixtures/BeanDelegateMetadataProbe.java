import java.beans.BeanDescriptor;
import java.beans.DefaultPersistenceDelegate;
import java.beans.Encoder;
import java.beans.Introspector;

public class BeanDelegateMetadataProbe extends Encoder {
    public static class Immutable {
        private final String title;
        public Immutable(String title) { this.title = title; }
        public String getTitle() { return title; }
    }

    public static void main(String[] args) throws Exception {
        BeanDescriptor metadata = Introspector.getBeanInfo(Immutable.class).getBeanDescriptor();
        DefaultPersistenceDelegate named = new DefaultPersistenceDelegate(new String[] {"title"});
        metadata.setValue("persistenceDelegate", named);
        BeanDelegateMetadataProbe out = new BeanDelegateMetadataProbe();
        System.out.println(out.getPersistenceDelegate(Immutable.class) == named);
        Immutable original = new Immutable("value");
        out.writeObject(original);
        Immutable copy = (Immutable) out.get(original);
        System.out.println(copy.getTitle() + ":" + (copy != original));
        DefaultPersistenceDelegate override = new DefaultPersistenceDelegate();
        out.setPersistenceDelegate(Immutable.class, override);
        System.out.println(out.getPersistenceDelegate(Immutable.class) == override);
        System.out.println(new Encoder().getPersistenceDelegate(Immutable.class) == named);
        metadata.setValue("persistenceDelegate", "invalid");
        try {
            new Encoder().getPersistenceDelegate(Immutable.class);
        } catch (ClassCastException expected) {
            System.out.println("invalid");
        }
    }
}
