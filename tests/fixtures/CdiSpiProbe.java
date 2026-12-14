import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Reception;
import jakarta.enterprise.event.TransactionPhase;
import jakarta.enterprise.inject.spi.*;
import jakarta.enterprise.inject.spi.configurator.AnnotatedFieldConfigurator;
import java.lang.annotation.Annotation;
import java.lang.reflect.Type;
import java.util.Collections;
import java.util.Set;
import java.util.function.Predicate;

public class CdiSpiProbe {
    static final class Metadata implements Bean<String>, PassivationCapable {
        public Class<?> getBeanClass() { return String.class; }
        public Set<InjectionPoint> getInjectionPoints() { return Collections.emptySet(); }
        public Set<Type> getTypes() { return Collections.singleton(String.class); }
        public Set<Annotation> getQualifiers() { return Collections.emptySet(); }
        public Class<? extends Annotation> getScope() { return Dependent.class; }
        public String getName() { return "probe"; }
        public Set<Class<? extends Annotation>> getStereotypes() { return Collections.emptySet(); }
        public boolean isAlternative() { return false; }
        public boolean isNullable() { return false; }
        public String getId() { return "probe-id"; }
        public String create(CreationalContext<String> context) { return "instance"; }
        public void destroy(String value, CreationalContext<String> context) {
            System.out.println("destroy " + value);
        }
    }

    static final class Observer implements ObserverMethod<String> {
        public Class<?> getBeanClass() { return CdiSpiProbe.class; }
        public Type getObservedType() { return String.class; }
        public Set<Annotation> getObservedQualifiers() { return Collections.emptySet(); }
        public Reception getReception() { return Reception.ALWAYS; }
        public TransactionPhase getTransactionPhase() { return TransactionPhase.IN_PROGRESS; }
        public void notify(String event) { System.out.println("received " + event); }
    }

    static final class Config implements AnnotatedFieldConfigurator<String> {
        public AnnotatedField<String> getAnnotated() { return null; }
        public Config add(Annotation annotation) { return this; }
        public Config remove(Predicate<Annotation> test) {
            System.out.println("remove " + test.test(null));
            return this;
        }
    }

    public static void main(String[] args) {
        Bean<String> bean = new Metadata();
        BeanAttributes<String> attributes = bean;
        System.out.println(attributes.getName() + " " + ((PassivationCapable)bean).getId());
        System.out.println(bean.getBeanClass().getName() + " " + attributes.getTypes().size());
        bean.destroy(bean.create(null), null);
        ObserverMethod<String> observer = new Observer();
        System.out.println(observer.getPriority() + " " + observer.isAsync());
        observer.notify(new EventContext<String>() {
            public String getEvent() { return "payload"; }
            public EventMetadata getMetadata() { return null; }
        });
        AnnotatedFieldConfigurator<String> config = new Config();
        System.out.println(config.removeAll() == config);
        System.out.println(SessionBeanType.valueOf("STATEFUL").ordinal());
        System.out.println(InterceptionType.values().length);
        CDIProvider provider = () -> null;
        System.out.println("provider " + provider.getPriority());
        InjectionTargetFactory<String> factory = b -> null;
        try { factory.configure(); throw new AssertionError(); }
        catch (UnsupportedOperationException ex) { System.out.println("unsupported"); }
        Throwable cause = new IllegalArgumentException("cause");
        DefinitionException ex = new DefinitionException("definition", cause);
        System.out.println(ex.getMessage() + " " + (ex.getCause() == cause));
        try { CDI.setCDIProvider(null); throw new AssertionError(); }
        catch (IllegalArgumentException | IllegalStateException expected) { System.out.println("rejected null"); }
        try { CDI.current(); throw new AssertionError("missing provider"); }
        catch (IllegalStateException expected) { System.out.println("no provider"); }
        CDI.setCDIProvider(() -> { throw new IllegalStateException("manual"); });
        try { CDI.current(); throw new AssertionError("inactive provider"); }
        catch (IllegalStateException expected) { System.out.println(expected.getMessage()); }
    }
}
