import jakarta.validation.*;
import java.lang.annotation.*;
import java.util.*;

public class ValidationPathProbe {
    @Target({ElementType.TYPE,ElementType.FIELD})
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface Broken {
        String message() default "default";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @Broken
    static class Form {
        @Broken String property = "abc";
    }
    static class Parent {
        @Valid Form child = new Form();
    }
    public static class Check implements ConstraintValidator<Broken,Object> {
        public boolean isValid(Object x, ConstraintValidatorContext ctx) {
            if (x instanceof String) {
                ctx.disableDefaultConstraintViolation();
                ctx.buildConstraintViolationWithTemplate("child").addPropertyNode("detail").addConstraintViolation();
                ctx.buildConstraintViolationWithTemplate("bean").addBeanNode().addConstraintViolation();
                return false;
            }
            ctx.buildConstraintViolationWithTemplate("simple").addPropertyNode("name").addConstraintViolation();
            ctx.buildConstraintViolationWithTemplate("nested").addPropertyNode("items")
               .addPropertyNode("amount").inContainer(List.class,0).inIterable().atIndex(3).addConstraintViolation();
            ctx.buildConstraintViolationWithTemplate("entry").addPropertyNode("labels")
               .addContainerElementNode("<map value>", Map.class,1).inIterable().atKey("test").addConstraintViolation();
            ctx.buildConstraintViolationWithTemplate("address").addPropertyNode("addresses")
               .addBeanNode().inIterable().atKey("home").addConstraintViolation();
            return false;
        }
    }
    static void show(Set<? extends ConstraintViolation<?>> violations) {
        List<String> rows = new ArrayList<>();
        for (ConstraintViolation<?> v : violations) {
            String s = v.getMessage() + " " + v.getPropertyPath() + " " +
                (v.getInvalidValue() instanceof Form) + " " + (v.getLeafBean() instanceof Form);
            for (Path.Node n : v.getPropertyPath()) {
                Class<?> type;
                Integer arg;
                if (n.getKind()==ElementKind.BEAN) {
                    Path.BeanNode b=n.as(Path.BeanNode.class);
                    type=b.getContainerClass(); arg=b.getTypeArgumentIndex();
                } else if (n.getKind()==ElementKind.PROPERTY) {
                    Path.PropertyNode p=n.as(Path.PropertyNode.class);
                    type=p.getContainerClass(); arg=p.getTypeArgumentIndex();
                } else {
                    Path.ContainerElementNode e=n.as(Path.ContainerElementNode.class);
                    type=e.getContainerClass(); arg=e.getTypeArgumentIndex();
                }
                s += " | " + n.getKind() + ":" + n.getName() + ":" + n + ":" + n.isInIterable()
                    + ":" + n.getIndex() + ":" + n.getKey() + ":" + type + ":" + arg;
            }
            rows.add(s);
        }
        Collections.sort(rows);
        for (String s : rows) System.out.println(s);
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v=factory.getValidator();
            show(v.validate(new Form()));
            show(v.validate(new Parent()));
            show(v.validateProperty(new Form(),"property"));
            show(v.validateValue(Form.class,"property","abc"));
        }
    }
}
