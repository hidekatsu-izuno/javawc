import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.Default;
import jakarta.validation.metadata.*;
import java.util.*;

public class ValidationImplicitGroupProbe {
    interface Extra {}
    interface Basic {
        @NotNull String getName();
        @NotNull(groups={Default.class, Extra.class}) String getTitle();
        @NotNull(groups=Extra.class) String getSpecial();
        List<@NotNull String> getItems();
        @NotNull String submit(@NotNull String data);
    }
    interface Extended extends Basic {
        @NotNull String getNote();
    }
    static class Form implements Extended {
        @NotNull String local;
        public String getName() { return null; }
        public String getTitle() { return null; }
        public String getSpecial() { return null; }
        public String getNote() { return null; }
        public List<String> getItems() { return Collections.singletonList(null); }
        public String submit(String data) { throw new AssertionError(); }
    }
    static void show(Set<? extends ConstraintViolation<?>> failures) {
        var paths = new ArrayList<String>();
        for (var v : failures) paths.add(v.getPropertyPath().toString());
        Collections.sort(paths);
        System.out.println(paths);
    }
    static String names(Collection<Class<?>> groups) {
        var values = new ArrayList<String>();
        for (var g : groups) values.add(g.getSimpleName());
        Collections.sort(values);
        return values.toString();
    }
    static void info(String name, ElementDescriptor element) {
        for (var d : element.getConstraintDescriptors()) {
            var annotation = (NotNull)d.getAnnotation();
            System.out.println(name + " " + names(d.getGroups()) + " "
                + names(Arrays.asList(annotation.groups())) + " "
                + names(Arrays.asList((Class<?>[])d.getAttributes().get("groups"))));
        }
        System.out.println(name + " matches "
            + element.findConstraints().unorderedAndMatchingGroups(Basic.class).hasConstraints());
    }
    public static void main(String[] args) throws Exception {
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var v = factory.getValidator();
            var form = new Form();
            var exec = v.forExecutables();
            var m = Form.class.getMethod("submit", String.class);
            for (var g : new Class<?>[]{Default.class, Basic.class, Extended.class, Extra.class}) {
                show(v.validate(form, g));
                show(v.validateProperty(form, "name", g));
                show(v.validateValue(Form.class, "title", null, g));
                show(exec.validateParameters(form, m, new Object[]{null}, g));
                show(exec.validateReturnValue(form, m, null, g));
            }
            var bean = v.getConstraintsForClass(Form.class);
            for (var key : new String[]{"local","name","title","special","note"})
                info(key, bean.getConstraintsForProperty(key));
            for (var item : bean.getConstraintsForProperty("items").getConstrainedContainerElementTypes())
                info("item", item);
            var method = bean.getConstraintsForMethod("submit", String.class);
            info("param", method.getParameterDescriptors().get(0));
            info("result", method.getReturnValueDescriptor());
            info("interface", v.getConstraintsForClass(Basic.class).getConstraintsForProperty("name"));
            info("extended", v.getConstraintsForClass(Extended.class).getConstraintsForProperty("name"));
            for (var target : new Class<?>[]{Form.class, Basic.class}) {
                for (var group : new Class<?>[]{Default.class, Basic.class}) {
                    var failures = v.validateValue(target, "name", null, group);
                    show(failures);
                    for (var failure : failures)
                        System.out.println(names(failure.getConstraintDescriptor().getGroups()));
                }
            }
        }
    }
}
