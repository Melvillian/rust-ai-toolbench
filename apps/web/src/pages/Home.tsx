import { ApiHello } from '../components/ApiHello'

export function Home() {
  return (
    <section>
      <h1 className="mb-4 text-2xl font-bold">Home</h1>
      <p className="mb-2">
        Edit <code>src/pages/Home.tsx</code> to make this page your own.
      </p>
      <ApiHello />
    </section>
  )
}
