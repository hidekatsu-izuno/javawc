package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.ClassConfig;
import jakarta.enterprise.inject.build.compatible.spi.Discovery;
import jakarta.enterprise.inject.build.compatible.spi.Enhancement;
import jakarta.enterprise.inject.build.compatible.spi.FieldConfig;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.enterprise.inject.build.compatible.spi.MethodConfig;
import jakarta.enterprise.inject.build.compatible.spi.MetaAnnotations;
import jakarta.enterprise.inject.build.compatible.spi.ScannedClasses;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.AnnotatedMember;
import jakarta.enterprise.inject.spi.AnnotatedParameter;
import jakarta.enterprise.lang.model.declarations.ClassInfo;
import jakarta.enterprise.lang.model.declarations.MethodInfo;
import jakarta.enterprise.lang.model.declarations.FieldInfo;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

@Dependent
@WebServlet("/")
public class ServletCdiDiscoveryProbe extends HttpServlet {
    public static class Extension implements BuildCompatibleExtension {
        private boolean ready;

        @jakarta.annotation.Priority(3000)
        @Discovery public void discover(ScannedClasses classes, Messages messages) {
            if (!ready) throw new IllegalStateException("discovery order");
            messages.warn("discovery-warning-警告");
            classes.add(Extra.class.getName());
        }

        @Discovery public void scan(Messages messages, MetaAnnotations meta, ScannedClasses classes) {
            if (meta.addQualifier(Flavor.class) == null
                    || meta.addStereotype(Feature.class).addAnnotation(ApplicationScoped.class) == null
                    || meta.addInterceptorBinding(Traced.class) == null)
                throw new AssertionError("missing class configuration");
            messages.info("discovery-info-情報");
            classes.add("probe.ServletCdiDiscoveryProbe$Plain");
            classes.add(Enhanced.class.getName());
            classes.add(Unrelated.class.getName());
            // The new stereotype was unknown during Weld's initial classpath scan.
            classes.add(Enabled.class.getName());
        }

        @jakarta.annotation.Priority(100)
        @Discovery public void prepare() { ready = true; }

        @Enhancement(types = {Wired.class, Untouched.class}, withAnnotations = Wire.class)
        public void field(FieldConfig config, Messages messages) {
            if (config.info().name().equals("state")) {
                config.addAnnotation(Inject.class);
                messages.info("enhancement-field");
            } else {
                messages.info("enhancement-skipped-field");
            }
        }

        @Enhancement(types = {Wired.class, Untouched.class}, withAnnotations = Wire.class)
        public void method(Messages messages, MethodConfig config) {
            if (config.info().isConstructor()) {
                if (!config.info().name().equals("probe.ServletCdiDiscoveryProbe$Wired"))
                    throw new AssertionError("unexpected constructor");
                messages.info("enhancement-constructor");
            } else if (config.info().name().equals("init")) {
                config.addAnnotation(Inject.class);
                messages.info("enhancement-method");
            } else {
                messages.info("enhancement-skipped-method");
            }
        }

        @Enhancement(types = Wired.class)
        public void mark(ClassConfig config) {
            config.addAnnotation(Track.class);
        }

        @Enhancement(types = Wired.class)
        public void inspectClass(ClassInfo info, Messages messages) {
            if (!info.isAbstract() && info.name().equals("probe.ServletCdiDiscoveryProbe$Wired"))
                messages.info("inspected-class");
        }

        @Enhancement(types = Wired.class)
        public void inspectField(FieldInfo info, Messages messages) {
            if (info.name().equals("state") && !info.isStatic() && !info.isFinal())
                messages.info("inspected-field");
        }

        @Enhancement(types = Wired.class)
        public void inspectMethod(MethodInfo info, Messages messages) {
            if (info.name().equals("other") && info.modifiers() == 2)
                messages.info("inspected-method");
        }

        @Enhancement(types = First.class)
        public void choose(ClassConfig config) {
            config.addAnnotation(Chosen.class);
        }

        @Enhancement(types = Counter.class, withSubtypes = true, withAnnotations = Track.class)
        public void enhance(ClassConfig config, Messages messages) {
            if (!ready) throw new AssertionError("lost discovery state or unexpected enhancement");
            ready = false;
            config.addAnnotation(ApplicationScoped.class);
            messages.info("enhancement-counter");
        }
    }

    public static class FailingExtension implements BuildCompatibleExtension {
        @Discovery public void fail(Messages messages) {
            messages.error("discovery-first-error");
            messages.error("discovery-second-error");
        }

        @jakarta.annotation.Priority(3000)
        @Discovery public void later(Messages messages) {
            messages.error(new Exception("discovery-exception"));
        }
    }

    @Dependent public static class Extra {
        public String value() { return "discovered"; }
    }
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Track {}

    public interface Counter {}
    public static class Plain implements Counter {}
    @Track public static class Unrelated {}
    @Track public static class UnlistedCounter implements Counter {}
    @Track public static class Enhanced implements Counter {
        private int requests;
        public int next() { return ++requests; }
    }
    @Dependent public static class Unlisted {}
    public static class UnlistedPlain {}

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.FIELD, ElementType.PARAMETER, ElementType.METHOD})
    public @interface Flavor { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Feature {}

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.METHOD})
    public @interface Traced {}

    @jakarta.inject.Qualifier
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.FIELD})
    public @interface Chosen {}
    @Dependent public static class First {}
    @Dependent public static class Second extends First {}
    @Inject @Chosen Instance<First> chosen;

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.FIELD)
    public @interface Wire {}

    @Dependent public static class State {
        int calls;
    }

    @Dependent public static class Wired {
        // A member annotation selects its declaring class for both callbacks.
        @Wire private State state;
        private State ignored;
        private void other(State value) { throw new AssertionError("unexpected initializer"); }
        private void init(State value) { state.calls += value == null ? 0 : 1; }
        private void init(Untouched value) { state.calls += value == null ? 0 : 2; }
    }

    @Dependent public static class Untouched {
        private State state;
        private void init(State value) { throw new AssertionError("unexpected method injection"); }
    }

    @Inject Wired wired;
    @Inject Instance<Wired> wiredBeans;
    @Inject Untouched untouched;

    private int enhancedPoints() {
        int fields = 0, methods = 0;
        for (var point : wiredBeans.getHandle().getBean().getInjectionPoints()) {
            var site = point.getAnnotated();
            AnnotatedMember<?> member;
            if (site instanceof AnnotatedField<?> field) {
                if (field.getJavaMember().isAnnotationPresent(Inject.class)
                        || !field.getJavaMember().isAnnotationPresent(Wire.class)
                        || field.getAnnotation(Wire.class) == null)
                    throw new AssertionError("unexpected field annotations");
                member = field;
                fields++;
            } else {
                var parameter = (AnnotatedParameter<?>) site;
                var callable = parameter.getDeclaringCallable();
                if (parameter.isAnnotationPresent(Inject.class)
                        || ((java.lang.reflect.Method) callable.getJavaMember()).isAnnotationPresent(Inject.class))
                    throw new AssertionError("method marker leaked outside CDI callable");
                member = callable;
                methods++;
            }
            if (!member.isAnnotationPresent(Inject.class) || member.getAnnotation(Inject.class) == null)
                throw new AssertionError("missing enhanced injection marker");
            int injected = 0;
            for (var annotation : member.getAnnotations())
                if (annotation instanceof Inject) injected++;
            if (injected != 1 || !member.getAnnotations(Inject.class).isEmpty()
                    || member.getAnnotations(Wire.class).size() != (site == member ? 1 : 0)
                    || member.getAnnotations().size() != (site == member ? 2 : 1))
                throw new AssertionError("unexpected CDI member annotation set");
            var declaring = member.getDeclaringType();
            if (declaring.getJavaClass().isAnnotationPresent(Track.class)
                    || !declaring.isAnnotationPresent(Track.class)
                    || declaring.getAnnotation(Track.class) == null
                    || declaring.getAnnotation(Dependent.class) == null
                    || !declaring.getAnnotations(Track.class).isEmpty()
                    || declaring.getAnnotations(Dependent.class).size() != 1
                    || declaring.getAnnotations().size() != 2)
                throw new AssertionError("unexpected declaring type annotations");
        }
        if (wired.state != null && (fields != 1 || methods != 2))
            throw new AssertionError("missing enhanced points");
        return fields + methods;
    }

    public interface Dessert { String name(); }
    @Dependent @Flavor("mint") public static class Mint implements Dessert {
        public String name() { return "mint"; }
    }
    @Dependent @Flavor("lemon") public static class Lemon implements Dessert {
        public String name() { return "lemon"; }
    }
    @Feature public static class NotScanned {}
    @Feature @Traced public static class Enabled {
        private int requests;
        public int next() { return ++requests; }
    }

    @Inject jakarta.enterprise.inject.spi.BeanManager manager;
    @Inject @Flavor("mint") Instance<Dessert> dessert;
    @Inject Instance<NotScanned> notScanned;
    @Inject Instance<Enabled> enabled;
    @Inject Instance<Extra> extra;
    @Inject Instance<Plain> plain;
    @Inject Instance<Enhanced> enhanced;
    @Inject Instance<UnlistedCounter> unlistedCounter;
    @Inject Instance<Unlisted> unlisted;
    @Inject Instance<UnlistedPlain> unlistedPlain;

    public String result() {
        var original = manager.createAnnotatedType(Wired.class);
        boolean wire = false;
        for (var field : original.getFields()) {
            if (field.isAnnotationPresent(Wire.class)) wire = true;
            if (field.isAnnotationPresent(Inject.class))
                throw new AssertionError("enhanced field in a fresh AnnotatedType");
        }
        if (!wire) throw new AssertionError("missing original annotation");
        for (var method : original.getMethods())
            if (method.isAnnotationPresent(Inject.class))
                throw new AssertionError("enhanced method in a fresh AnnotatedType");
        boolean registered = !extra.isUnsatisfied();
        if (manager.isQualifier(Flavor.class) != registered
                || manager.isStereotype(Feature.class) != registered
                || manager.isInterceptorBinding(Traced.class) != registered)
            throw new AssertionError("injected manager did not see discovery metadata");
        if (registered) {
            var feature = manager.getStereotypeDefinition(Feature.class);
            var traced = manager.getInterceptorBindingDefinition(Traced.class);
            if (feature.size() != 4 || traced.size() != 3)
                throw new AssertionError("unexpected meta-annotation count");
            boolean scope = false;
            for (var annotation : feature)
                if (annotation.annotationType() == ApplicationScoped.class) scope = true;
            if (!scope || Feature.class.isAnnotationPresent(ApplicationScoped.class))
                throw new AssertionError("CDI metadata must be isolated from reflection");
        }
        if (wired.ignored != null || untouched.state != null)
            throw new AssertionError("unexpected field injection");
        if (!notScanned.isUnsatisfied() || !unlisted.isUnsatisfied() || !unlistedPlain.isUnsatisfied()
                || !unlistedCounter.isUnsatisfied())
            throw new AssertionError("discovery leaked to an unlisted class");
        return (extra.isUnsatisfied() ? "missing" : extra.get().value())
                + " plain=" + plain.isResolvable()
                + " wired=" + (wired.state == null ? 0 : wired.state.calls)
                + " points=" + enhancedPoints()
                + " chosen=" + chosen.isResolvable()
                + " flavor=" + (dessert.isAmbiguous() ? "ambiguous" : dessert.get().name())
                + " feature=" + (enabled.isResolvable() ? enabled.get().next() : 0)
                + " enhanced=" + (enhanced.isResolvable() ? enhanced.get().next() : 0);
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
