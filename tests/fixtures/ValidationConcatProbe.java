import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationConcatProbe {
    public static class Entry {
        String calls="";
        final String name;
        Entry(String name){this.name=name;}
        public String getName(){calls+="n"; return name;}
        public Integer getCount(){calls+="c";return 2;}
        public boolean isEnabled(){calls+="e";return name!=null;}
    }
    @Null(message="${'item:' += validatedValue.name += '/' += validatedValue.count + 1}"
        +"|${validatedValue.enabled ? 'active:' += validatedValue.name : 'none'}"
        +"|${'x+=y' += (validatedValue.enabled ? validatedValue.count : 0)}"
        +"|${'a' += null += 'b'}")
    Entry entry;
    @Size(min=3,message="${min += '>' += validatedValue}|${1 + 2 += '!' += 2 * 3}")
    String text="x";
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try(var f=Validation.buildDefaultValidatorFactory()){
            var v=f.getValidator();
            var form=new ValidationConcatProbe();
            for(String name:new String[]{"A",null,"${validatedValue.count}"}) {
                form.entry=new Entry(name);
                for(var failure:v.validateProperty(form,"entry"))
                    System.out.println(failure.getMessage()+" "+form.entry.calls);
            }
            for(var failure:v.validateProperty(form,"text"))
                System.out.println(failure.getMessage());
        }
    }
}
