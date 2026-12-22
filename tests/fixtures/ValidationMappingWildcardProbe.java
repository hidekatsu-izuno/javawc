package example;

import jakarta.validation.*;
import java.util.*;

public class ValidationMappingWildcardProbe {
    public static class Row {
        List<?> any = Collections.singletonList(null);
        List<? super String> lower = Collections.singletonList(null);
        List<? extends Number> upper = Collections.singletonList(null);
    }
    static void check(Validator validator) {
        var bean = validator.getConstraintsForClass(Row.class);
        for (String key : new String[]{"any", "lower", "upper"}) {
            var property = bean.getConstraintsForProperty(key);
            if (property == null) {
                System.out.println(key + " absent");
                continue;
            }
            for (var child : property.getConstrainedContainerElementTypes())
                System.out.println(key + " " + child.getElementClass());
        }
        var paths = new ArrayList<String>();
        for (var failure : validator.validate(new Row()))
            paths.add(failure.getPropertyPath().toString());
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) {
        try (var f = Validation.buildDefaultValidatorFactory();
             var g = Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()) {
            check(f.getValidator());
            check(g.getValidator());
        }
    }
}
