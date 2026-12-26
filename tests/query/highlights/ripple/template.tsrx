export function App() @{
//              ^ @function
//                    ^ @keyword.control
  const list = [1];
  <ul class="names">
// ^ @tag
//    ^ @attribute
    @for (const item of list) {
//  ^ @keyword.control
//        ^ @keyword.storage
      <li>{item}</li>
//         ^ @variable
    }
  </ul>
}
