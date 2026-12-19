package example;

import jakarta.ws.rs.*;

@Path("recursive")
public class RecursiveBean {
    @BeanParam public RecursiveBean child;

    @GET public String read(@BeanParam RecursiveBean arg) {
        return "unreachable";
    }
}
